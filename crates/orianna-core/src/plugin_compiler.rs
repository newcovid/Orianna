//! Hardened, AST-based Plugin SQL Compiler & Structural Validator.
//!
//! Eliminates all raw string interpolation SQL injection surfaces from v1.1:
//! - Entity, aggregate, sort direction, and match result are strict enums.
//! - Column names are verified against per-entity whitelists from `metrics.rs`.
//! - Custom `expression` formulas are parsed by a recursive-descent arithmetic/function
//!   parser and re-emitted canonically from the AST.
//! - Aliases (including Unicode like Chinese labels) are character-validated and safely quoted.
//! - All filter values use SQLite bound parameters (`?1`, `?2`, ...).

use serde::de::{self, Deserializer, SeqAccess, Visitor};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::HashSet;
use std::fmt;

use crate::error::{CoreError, CoreResult};
use crate::metrics::{
    is_self_item_derived_column, is_team_context_column, is_valid_column_for_entity,
    ANTI_HEAL_COMPLETED_ITEM_IDS, ANTI_HEAL_ITEM_IDS, ANTI_SHIELD_ITEM_IDS, TEAM_CONTEXT_COLUMNS,
};

pub const MAX_FILTER_LIMIT: u32 = 2000;
pub const MAX_OUTPUT_LIMIT: u32 = 500;
pub const MAX_EXPRESSION_LEN: usize = 1024;
pub const MAX_EXPR_DEPTH: usize = 24;
pub const MAX_FILTER_CONDITIONS: usize = 16;
pub const MAX_CONDITION_LIST_LEN: usize = 128;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum OneOrMany<T> {
    One(T),
    Many(Vec<T>),
}

impl<T> OneOrMany<T> {
    pub fn into_vec(self) -> Vec<T> {
        match self {
            OneOrMany::One(v) => vec![v],
            OneOrMany::Many(v) => v,
        }
    }

    pub fn as_slice_len(&self) -> usize {
        match self {
            OneOrMany::One(_) => 1,
            OneOrMany::Many(v) => v.len(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PluginEntity {
    #[default]
    #[serde(rename = "match_games")]
    MatchGames,
    #[serde(rename = "match_items")]
    MatchItems,
    #[serde(rename = "match_augments")]
    MatchAugments,
}

impl PluginEntity {
    pub fn as_str(self) -> &'static str {
        match self {
            PluginEntity::MatchGames => "match_games",
            PluginEntity::MatchItems => "match_items",
            PluginEntity::MatchAugments => "match_augments",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MatchResultFilter {
    Win,
    Loss,
    All,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AggregateFn {
    Avg,
    Sum,
    Max,
    Min,
    Count,
}

impl AggregateFn {
    pub fn sql_name(self) -> &'static str {
        match self {
            AggregateFn::Avg => "AVG",
            AggregateFn::Sum => "SUM",
            AggregateFn::Max => "MAX",
            AggregateFn::Min => "MIN",
            AggregateFn::Count => "COUNT",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SortDirection {
    #[serde(rename = "ASC", alias = "asc")]
    Asc,
    #[serde(rename = "DESC", alias = "desc")]
    Desc,
}

impl SortDirection {
    pub fn sql_name(self) -> &'static str {
        match self {
            SortDirection::Asc => "ASC",
            SortDirection::Desc => "DESC",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FilterOp {
    #[serde(rename = "=", alias = "eq", alias = "EQ")]
    Eq,
    #[serde(rename = "!=", alias = "ne", alias = "neq", alias = "NE", alias = "<>")]
    Ne,
    #[serde(rename = ">", alias = "gt", alias = "GT")]
    Gt,
    #[serde(rename = ">=", alias = "gte", alias = "GTE")]
    Gte,
    #[serde(rename = "<", alias = "lt", alias = "LT")]
    Lt,
    #[serde(rename = "<=", alias = "lte", alias = "LTE")]
    Lte,
    #[serde(rename = "in", alias = "IN")]
    In,
    #[serde(rename = "not_in", alias = "notIn", alias = "NOT_IN", alias = "NOT IN")]
    NotIn,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FilterScalar {
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FilterValue {
    List(Vec<FilterScalar>),
    Scalar(FilterScalar),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilterCondition {
    pub field: String,
    #[serde(alias = "operator")]
    pub op: FilterOp,
    pub value: FilterValue,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PluginFilters {
    pub limit: Option<u32>,
    #[serde(alias = "match_result")]
    pub match_result: Option<MatchResultFilter>,
    #[serde(alias = "queue_id", alias = "queueIds", alias = "queue_ids")]
    pub queue_id: Option<OneOrMany<i64>>,
    #[serde(alias = "champion_id", alias = "championIds", alias = "champion_ids")]
    pub champion_id: Option<OneOrMany<i64>>,
    #[serde(alias = "positions")]
    pub position: Option<OneOrMany<String>>,
    #[serde(alias = "augment_id", alias = "augmentIds", alias = "augment_ids")]
    pub augment_id: Option<OneOrMany<i64>>,
    #[serde(alias = "item_id", alias = "itemIds", alias = "item_ids")]
    pub item_id: Option<OneOrMany<i64>>,
    #[serde(default, alias = "where")]
    pub conditions: Option<Vec<FilterCondition>>,
    #[serde(default, alias = "min_game_creation")]
    pub min_game_creation: Option<i64>,
    #[serde(default, alias = "max_game_creation")]
    pub max_game_creation: Option<i64>,
}

fn deserialize_optional_filters<'de, D>(deserializer: D) -> Result<Option<PluginFilters>, D::Error>
where
    D: Deserializer<'de>,
{
    struct FiltersVisitor;
    impl<'de> Visitor<'de> for FiltersVisitor {
        type Value = Option<PluginFilters>;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("null, a PluginFilters object, or an array of FilterCondition")
        }

        fn visit_none<E>(self) -> Result<Self::Value, E>
        where
            E: de::Error,
        {
            Ok(None)
        }

        fn visit_unit<E>(self) -> Result<Self::Value, E>
        where
            E: de::Error,
        {
            Ok(None)
        }

        fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
        where
            A: SeqAccess<'de>,
        {
            let mut conds = Vec::new();
            while let Some(item) = seq.next_element::<FilterCondition>()? {
                conds.push(item);
            }
            Ok(Some(PluginFilters {
                conditions: Some(conds),
                ..Default::default()
            }))
        }

        fn visit_map<M>(self, map: M) -> Result<Self::Value, M::Error>
        where
            M: de::MapAccess<'de>,
        {
            let filters =
                PluginFilters::deserialize(de::value::MapAccessDeserializer::new(map))?;
            Ok(Some(filters))
        }
    }

    deserializer.deserialize_any(FiltersVisitor)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginMetric {
    pub field: Option<String>,
    pub expression: Option<String>,
    #[serde(alias = "aggregation")]
    pub aggregate: Option<AggregateFn>,
    #[serde(default)]
    pub distinct: Option<bool>,
    #[serde(alias = "label")]
    pub alias: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginSortBy {
    pub field: String,
    pub direction: SortDirection,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginDataQuery {
    #[serde(default)]
    pub entity: PluginEntity,
    #[serde(default, deserialize_with = "deserialize_optional_filters")]
    pub filters: Option<PluginFilters>,
    /// Ergonomic fallback when callers place `limit` on `dataQuery` instead of `dataQuery.filters`.
    #[serde(default)]
    pub limit: Option<u32>,
    #[serde(default)]
    pub group_by: Option<Vec<String>>,
    pub metrics: Vec<PluginMetric>,
    #[serde(default)]
    pub sort_by: Option<PluginSortBy>,
    #[serde(default)]
    pub output_limit: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GlobalFilters {
    #[serde(default)]
    pub queue_id: Option<Vec<i64>>,
    #[serde(default)]
    pub position: Option<Vec<String>>,
    #[serde(default)]
    pub champion_id: Option<Vec<i64>>,
}

impl GlobalFilters {
    pub fn is_empty(&self) -> bool {
        let has_queue = self
            .queue_id
            .as_ref()
            .map(|v| v.iter().any(|&id| id > 0))
            .unwrap_or(false);
        let has_pos = self
            .position
            .as_ref()
            .map(|v| v.iter().any(|s| !s.trim().is_empty()))
            .unwrap_or(false);
        let has_champ = self
            .champion_id
            .as_ref()
            .map(|v| v.iter().any(|&id| id > 0))
            .unwrap_or(false);
        !has_queue && !has_pos && !has_champ
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginConfig {
    pub manifest: Value,
    pub layout: Value,
    pub data_query: PluginDataQuery,
    pub visualization: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerQueryInput {
    pub puuid: String,
    pub game_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerDataset {
    pub player: PlayerQueryInput,
    pub rows: Vec<Map<String, Value>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationReport {
    pub valid: bool,
    pub errors: Vec<String>,
    pub compiled_sql_preview: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SqlParam {
    Int(i64),
    Float(f64),
    Text(String),
}

#[derive(Debug, Clone)]
pub struct CompiledQuery {
    pub sql: String,
    pub params: Vec<SqlParam>,
}

/// Validate a metric alias. Allows Unicode letters/digits/underscore (e.g. `avg_kda`, `战斗`),
/// forbids quotes, whitespace, SQL operators, punctuation, and control characters.
pub fn validate_alias(alias: &str) -> CoreResult<()> {
    let trimmed = alias.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 64 {
        return Err(CoreError::PluginValidation(format!(
            "别名 '{}' 长度必须在 1~64 字符之间",
            alias
        )));
    }
    if trimmed != alias {
        return Err(CoreError::PluginValidation(format!(
            "别名 '{}' 不允许包含首尾空格",
            alias
        )));
    }
    let mut chars = trimmed.chars();
    let first = chars.next().unwrap();
    if !(first.is_alphabetic() || first == '_') {
        return Err(CoreError::PluginValidation(format!(
            "别名 '{}' 必须以字母、汉字或下划线开头",
            alias
        )));
    }
    for c in chars {
        if !(c.is_alphanumeric() || c == '_') {
            return Err(CoreError::PluginValidation(format!(
                "别名 '{}' 包含非法字符 '{}'（仅允许字母/汉字/数字/下划线，禁止空格和斜杠等标点；中文展示名请写在 visualization.series[].name）",
                alias, c
            )));
        }
    }
    Ok(())
}

fn quote_ident(ident: &str) -> String {
    format!("\"{}\"", ident)
}

// =========================================================================
// Safe Recursive-Descent Expression Parser & Canonical SQL Emitter
// =========================================================================

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Ident(String),
    Number(String),
    Plus,
    Minus,
    Star,
    Slash,
    LParen,
    RParen,
    Comma,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

fn tokenize_expression(input: &str) -> CoreResult<Vec<Token>> {
    if input.len() > MAX_EXPRESSION_LEN {
        return Err(CoreError::ExpressionParse(format!(
            "公式长度超过上限 ({} 字节)",
            MAX_EXPRESSION_LEN
        )));
    }

    let bytes = input.as_bytes();
    let mut i = 0;
    let mut tokens = Vec::new();

    while i < bytes.len() {
        let b = bytes[i];
        match b {
            b' ' | b'\t' | b'\r' | b'\n' => i += 1,
            b'+' => {
                tokens.push(Token::Plus);
                i += 1;
            }
            b'-' => {
                tokens.push(Token::Minus);
                i += 1;
            }
            b'*' => {
                tokens.push(Token::Star);
                i += 1;
            }
            b'/' => {
                tokens.push(Token::Slash);
                i += 1;
            }
            b'(' => {
                tokens.push(Token::LParen);
                i += 1;
            }
            b')' => {
                tokens.push(Token::RParen);
                i += 1;
            }
            b',' => {
                tokens.push(Token::Comma);
                i += 1;
            }
            b'=' => {
                tokens.push(Token::Eq);
                i += 1;
            }
            b'!' if i + 1 < bytes.len() && bytes[i + 1] == b'=' => {
                tokens.push(Token::Ne);
                i += 2;
            }
            b'<' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'=' {
                    tokens.push(Token::Le);
                    i += 2;
                } else if i + 1 < bytes.len() && bytes[i + 1] == b'>' {
                    tokens.push(Token::Ne);
                    i += 2;
                } else {
                    tokens.push(Token::Lt);
                    i += 1;
                }
            }
            b'>' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'=' {
                    tokens.push(Token::Ge);
                    i += 2;
                } else {
                    tokens.push(Token::Gt);
                    i += 1;
                }
            }
            b'0'..=b'9' => {
                let start = i;
                let mut seen_dot = false;
                while i < bytes.len() {
                    if bytes[i].is_ascii_digit() {
                        i += 1;
                    } else if bytes[i] == b'.' && !seen_dot {
                        seen_dot = true;
                        i += 1;
                    } else {
                        break;
                    }
                }
                let num_str = &input[start..i];
                if num_str.ends_with('.') {
                    return Err(CoreError::ExpressionParse(format!(
                        "非法的数字字面量: '{}'",
                        num_str
                    )));
                }
                tokens.push(Token::Number(num_str.to_string()));
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                let start = i;
                while i < bytes.len()
                    && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_')
                {
                    i += 1;
                }
                tokens.push(Token::Ident(input[start..i].to_string()));
            }
            _ => {
                return Err(CoreError::ExpressionParse(format!(
                    "公式包含非法字符: '{}'",
                    input[i..].chars().next().unwrap_or('?')
                )));
            }
        }
    }

    if tokens.is_empty() {
        return Err(CoreError::ExpressionParse("公式不能为空".into()));
    }

    Ok(tokens)
}

#[derive(Debug, Clone)]
enum ExprAst {
    Null,
    Number(String),
    Column(String),
    UnaryNeg(Box<ExprAst>),
    UnaryNot(Box<ExprAst>),
    Binary {
        op: &'static str,
        lhs: Box<ExprAst>,
        rhs: Box<ExprAst>,
    },
    InList {
        expr: Box<ExprAst>,
        negated: bool,
        list: Vec<ExprAst>,
    },
    IsNull {
        expr: Box<ExprAst>,
        negated: bool,
    },
    CaseWhen {
        branches: Vec<(ExprAst, ExprAst)>,
        else_expr: Option<Box<ExprAst>>,
    },
    FuncCall {
        name: &'static str,
        args: Vec<ExprAst>,
    },
    Cast {
        expr: Box<ExprAst>,
        target_type: &'static str,
    },
}

impl ExprAst {
    fn to_sql(&self) -> String {
        match self {
            ExprAst::Null => "NULL".to_string(),
            ExprAst::Number(n) => n.clone(),
            ExprAst::Column(c) => c.clone(),
            ExprAst::UnaryNeg(inner) => format!("(-({}))", inner.to_sql()),
            ExprAst::UnaryNot(inner) => format!("(NOT ({}))", inner.to_sql()),
            ExprAst::Binary { op, lhs, rhs } => {
                format!("({} {} {})", lhs.to_sql(), op, rhs.to_sql())
            }
            ExprAst::InList {
                expr,
                negated,
                list,
            } => {
                let items: Vec<String> = list.iter().map(|e| e.to_sql()).collect();
                let kw = if *negated { "NOT IN" } else { "IN" };
                format!("({} {} ({}))", expr.to_sql(), kw, items.join(", "))
            }
            ExprAst::IsNull { expr, negated } => {
                let kw = if *negated { "IS NOT NULL" } else { "IS NULL" };
                format!("({} {})", expr.to_sql(), kw)
            }
            ExprAst::CaseWhen {
                branches,
                else_expr,
            } => {
                let mut s = String::from("(CASE");
                for (cond, then_e) in branches {
                    s.push_str(&format!(" WHEN {} THEN {}", cond.to_sql(), then_e.to_sql()));
                }
                if let Some(el) = else_expr {
                    s.push_str(&format!(" ELSE {}", el.to_sql()));
                }
                s.push_str(" END)");
                s
            }
            ExprAst::FuncCall { name, args } => {
                let rendered: Vec<String> = args.iter().map(|a| a.to_sql()).collect();
                format!("{}({})", name, rendered.join(", "))
            }
            ExprAst::Cast { expr, target_type } => {
                format!("CAST({} AS {})", expr.to_sql(), target_type)
            }
        }
    }
}

struct ExprParser<'a> {
    tokens: Vec<Token>,
    pos: usize,
    depth: usize,
    entity: &'a str,
    referenced_cols: HashSet<String>,
}

impl<'a> ExprParser<'a> {
    fn new(tokens: Vec<Token>, entity: &'a str) -> Self {
        Self {
            tokens,
            pos: 0,
            depth: 0,
            entity,
            referenced_cols: HashSet::new(),
        }
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn peek_ident_eq(&self, kw: &str) -> bool {
        matches!(self.peek(), Some(Token::Ident(s)) if s.eq_ignore_ascii_case(kw))
    }

    fn next(&mut self) -> Option<Token> {
        if self.pos < self.tokens.len() {
            let tok = self.tokens[self.pos].clone();
            self.pos += 1;
            Some(tok)
        } else {
            None
        }
    }

    fn enter_depth(&mut self) -> CoreResult<()> {
        self.depth += 1;
        if self.depth > MAX_EXPR_DEPTH {
            return Err(CoreError::ExpressionParse(format!(
                "公式嵌套层级超过上限 ({})",
                MAX_EXPR_DEPTH
            )));
        }
        Ok(())
    }

    fn leave_depth(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    fn parse(mut self) -> CoreResult<(ExprAst, HashSet<String>)> {
        let ast = self.parse_or()?;
        if self.pos < self.tokens.len() {
            return Err(CoreError::ExpressionParse(format!(
                "公式末尾存在多余标记: {:?}",
                self.tokens[self.pos]
            )));
        }
        Ok((ast, self.referenced_cols))
    }

    fn parse_or(&mut self) -> CoreResult<ExprAst> {
        let mut lhs = self.parse_and()?;
        while self.peek_ident_eq("OR") {
            self.next();
            let rhs = self.parse_and()?;
            lhs = ExprAst::Binary {
                op: "OR",
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_and(&mut self) -> CoreResult<ExprAst> {
        let mut lhs = self.parse_not()?;
        while self.peek_ident_eq("AND") {
            self.next();
            let rhs = self.parse_not()?;
            lhs = ExprAst::Binary {
                op: "AND",
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_not(&mut self) -> CoreResult<ExprAst> {
        if self.peek_ident_eq("NOT") {
            self.next();
            self.enter_depth()?;
            let inner = self.parse_not();
            self.leave_depth();
            return Ok(ExprAst::UnaryNot(Box::new(inner?)));
        }
        self.parse_comparison()
    }

    fn parse_comparison(&mut self) -> CoreResult<ExprAst> {
        let lhs = self.parse_additive()?;

        if self.peek_ident_eq("IS") {
            self.next();
            let negated = if self.peek_ident_eq("NOT") {
                self.next();
                true
            } else {
                false
            };
            if !self.peek_ident_eq("NULL") {
                return Err(CoreError::ExpressionParse(
                    "IS 后面仅支持 NULL 或 NOT NULL".into(),
                ));
            }
            self.next();
            return Ok(ExprAst::IsNull {
                expr: Box::new(lhs),
                negated,
            });
        }

        if self.peek_ident_eq("NOT") {
            if matches!(self.tokens.get(self.pos + 1), Some(Token::Ident(s)) if s.eq_ignore_ascii_case("IN"))
            {
                self.next(); // NOT
                self.next(); // IN
                let list = self.parse_in_list()?;
                return Ok(ExprAst::InList {
                    expr: Box::new(lhs),
                    negated: true,
                    list,
                });
            }
        } else if self.peek_ident_eq("IN") {
            self.next();
            let list = self.parse_in_list()?;
            return Ok(ExprAst::InList {
                expr: Box::new(lhs),
                negated: false,
                list,
            });
        }

        let op = match self.peek() {
            Some(Token::Eq) => Some("="),
            Some(Token::Ne) => Some("!="),
            Some(Token::Lt) => Some("<"),
            Some(Token::Le) => Some("<="),
            Some(Token::Gt) => Some(">"),
            Some(Token::Ge) => Some(">="),
            _ => None,
        };
        if let Some(op_str) = op {
            self.next();
            let rhs = self.parse_additive()?;
            return Ok(ExprAst::Binary {
                op: op_str,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            });
        }

        Ok(lhs)
    }

    fn parse_in_list(&mut self) -> CoreResult<Vec<ExprAst>> {
        if !matches!(self.next(), Some(Token::LParen)) {
            return Err(CoreError::ExpressionParse("IN 后缺少左括号 '('".into()));
        }
        let mut items = Vec::new();
        loop {
            items.push(self.parse_additive()?);
            if items.len() > MAX_CONDITION_LIST_LEN {
                return Err(CoreError::PluginValidation(format!(
                    "IN 列表元素数量超过上限 ({})",
                    MAX_CONDITION_LIST_LEN
                )));
            }
            match self.peek() {
                Some(Token::Comma) => {
                    self.next();
                }
                Some(Token::RParen) => {
                    self.next();
                    break;
                }
                _ => {
                    return Err(CoreError::ExpressionParse(
                        "IN 列表缺少逗号或右括号 ')'".into(),
                    ))
                }
            }
        }
        Ok(items)
    }

    fn parse_additive(&mut self) -> CoreResult<ExprAst> {
        let mut lhs = self.parse_multiplicative()?;
        while let Some(tok) = self.peek() {
            let op = match tok {
                Token::Plus => "+",
                Token::Minus => "-",
                _ => break,
            };
            self.next();
            let rhs = self.parse_multiplicative()?;
            lhs = ExprAst::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_multiplicative(&mut self) -> CoreResult<ExprAst> {
        let mut lhs = self.parse_unary()?;
        while let Some(tok) = self.peek() {
            let op = match tok {
                Token::Star => "*",
                Token::Slash => "/",
                _ => break,
            };
            self.next();
            let rhs = self.parse_unary()?;
            lhs = ExprAst::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self) -> CoreResult<ExprAst> {
        if matches!(self.peek(), Some(Token::Minus)) {
            self.next();
            self.enter_depth()?;
            let inner = self.parse_unary();
            self.leave_depth();
            return Ok(ExprAst::UnaryNeg(Box::new(inner?)));
        }
        if matches!(self.peek(), Some(Token::Plus)) {
            self.next();
            return self.parse_unary();
        }
        self.parse_primary()
    }

    fn parse_case_when(&mut self) -> CoreResult<ExprAst> {
        self.enter_depth()?;
        let mut branches = Vec::new();
        while self.peek_ident_eq("WHEN") {
            self.next();
            let cond = self.parse_or()?;
            if !self.peek_ident_eq("THEN") {
                self.leave_depth();
                return Err(CoreError::ExpressionParse(
                    "CASE WHEN 缺少关键字 THEN".into(),
                ));
            }
            self.next();
            let then_expr = self.parse_or()?;
            branches.push((cond, then_expr));
        }
        if branches.is_empty() {
            self.leave_depth();
            return Err(CoreError::ExpressionParse(
                "CASE 表达式至少需要一个 WHEN ... THEN 分支".into(),
            ));
        }
        let else_expr = if self.peek_ident_eq("ELSE") {
            self.next();
            Some(Box::new(self.parse_or()?))
        } else {
            None
        };
        if !self.peek_ident_eq("END") {
            self.leave_depth();
            return Err(CoreError::ExpressionParse(
                "CASE 表达式缺少结束关键字 END".into(),
            ));
        }
        self.next();
        self.leave_depth();
        Ok(ExprAst::CaseWhen {
            branches,
            else_expr,
        })
    }

    fn parse_primary(&mut self) -> CoreResult<ExprAst> {
        match self.next() {
            Some(Token::Number(n)) => Ok(ExprAst::Number(n)),
            Some(Token::LParen) => {
                self.enter_depth()?;
                let expr = self.parse_or();
                self.leave_depth();
                let expr = expr?;
                if !matches!(self.next(), Some(Token::RParen)) {
                    return Err(CoreError::ExpressionParse("缺少右括号 ')'".into()));
                }
                Ok(expr)
            }
            Some(Token::Ident(name)) => {
                if name.eq_ignore_ascii_case("NULL") {
                    return Ok(ExprAst::Null);
                }
                if name.eq_ignore_ascii_case("CASE") {
                    return self.parse_case_when();
                }
                if matches!(self.peek(), Some(Token::LParen)) {
                    self.next(); // consume '('
                    self.parse_function_call(&name)
                } else {
                    if !is_valid_column_for_entity(self.entity, &name) {
                        return Err(CoreError::PluginValidation(format!(
                            "公式引用了未授权或不属于实体 '{}' 的字段: '{}'",
                            self.entity, name
                        )));
                    }
                    self.referenced_cols.insert(name.clone());
                    Ok(ExprAst::Column(name))
                }
            }
            other => Err(CoreError::ExpressionParse(format!(
                "公式语法错误，意外标记: {:?}",
                other
            ))),
        }
    }

    fn parse_function_call(&mut self, raw_name: &str) -> CoreResult<ExprAst> {
        self.enter_depth()?;
        let res = self.parse_function_call_inner(raw_name);
        self.leave_depth();
        res
    }

    fn parse_function_call_inner(&mut self, raw_name: &str) -> CoreResult<ExprAst> {
        let upper = raw_name.to_ascii_uppercase();
        if upper == "CAST" {
            let expr = self.parse_or()?;
            match self.next() {
                Some(Token::Ident(kw)) if kw.eq_ignore_ascii_case("AS") => {}
                _ => {
                    return Err(CoreError::ExpressionParse(
                        "CAST 语法错误，期望关键字 AS".into(),
                    ))
                }
            }
            let target_type = match self.next() {
                Some(Token::Ident(ty)) if ty.eq_ignore_ascii_case("REAL") => "REAL",
                Some(Token::Ident(ty)) if ty.eq_ignore_ascii_case("INTEGER") => "INTEGER",
                other => {
                    return Err(CoreError::PluginValidation(format!(
                        "CAST 仅支持转换为 REAL 或 INTEGER，不支持: {:?}",
                        other
                    )))
                }
            };
            if !matches!(self.next(), Some(Token::RParen)) {
                return Err(CoreError::ExpressionParse("CAST 缺少右括号 ')'".into()));
            }
            return Ok(ExprAst::Cast {
                expr: Box::new(expr),
                target_type,
            });
        }

        let (canonical_name, min_args, max_args): (&'static str, usize, usize) =
            match upper.as_str() {
                "MAX" => ("MAX", 2, 8),
                "MIN" => ("MIN", 2, 8),
                "ABS" => ("ABS", 1, 1),
                "ROUND" => ("ROUND", 1, 2),
                "IFNULL" => ("IFNULL", 2, 2),
                "COALESCE" => ("COALESCE", 2, 8),
                "NULLIF" => ("NULLIF", 2, 2),
                _ => {
                    return Err(CoreError::PluginValidation(format!(
                        "公式调用了未授权的函数: '{}'",
                        raw_name
                    )))
                }
            };

        let mut args = Vec::new();
        if !matches!(self.peek(), Some(Token::RParen)) {
            loop {
                args.push(self.parse_or()?);
                match self.peek() {
                    Some(Token::Comma) => {
                        self.next();
                    }
                    Some(Token::RParen) => break,
                    _ => {
                        return Err(CoreError::ExpressionParse(format!(
                            "函数 {} 参数列表缺少逗号或右括号",
                            canonical_name
                        )))
                    }
                }
            }
        }

        if !matches!(self.next(), Some(Token::RParen)) {
            return Err(CoreError::ExpressionParse(format!(
                "函数 {} 缺少右括号 ')'",
                canonical_name
            )));
        }

        if args.len() < min_args || args.len() > max_args {
            return Err(CoreError::PluginValidation(format!(
                "函数 {} 参数个数不合法: 期望 {}~{} 个，实际 {} 个",
                canonical_name,
                min_args,
                max_args,
                args.len()
            )));
        }

        Ok(ExprAst::FuncCall {
            name: canonical_name,
            args,
        })
    }
}

pub fn compile_safe_expression(expr: &str, entity: PluginEntity) -> CoreResult<String> {
    let (sql, _) = compile_safe_expression_with_cols(expr, entity)?;
    Ok(sql)
}

fn compile_safe_expression_with_cols(
    expr: &str,
    entity: PluginEntity,
) -> CoreResult<(String, HashSet<String>)> {
    let tokens = tokenize_expression(expr)?;
    let parser = ExprParser::new(tokens, entity.as_str());
    let (ast, cols) = parser.parse()?;
    Ok((ast.to_sql(), cols))
}

fn format_id_list(ids: &[i64]) -> String {
    ids.iter()
        .map(|id| id.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

fn build_any_slot_in_sql(ids: &[i64]) -> String {
    let list = format_id_list(ids);
    format!(
        "(bg.item0 IN ({l}) OR bg.item1 IN ({l}) OR bg.item2 IN ({l}) OR bg.item3 IN ({l}) OR bg.item4 IN ({l}) OR bg.item5 IN ({l}))",
        l = list
    )
}

fn build_count_slot_in_sql(ids: &[i64]) -> String {
    let list = format_id_list(ids);
    format!(
        "((CASE WHEN bg.item0 IN ({l}) THEN 1 ELSE 0 END) + \
          (CASE WHEN bg.item1 IN ({l}) THEN 1 ELSE 0 END) + \
          (CASE WHEN bg.item2 IN ({l}) THEN 1 ELSE 0 END) + \
          (CASE WHEN bg.item3 IN ({l}) THEN 1 ELSE 0 END) + \
          (CASE WHEN bg.item4 IN ({l}) THEN 1 ELSE 0 END) + \
          (CASE WHEN bg.item5 IN ({l}) THEN 1 ELSE 0 END))",
        l = list
    )
}

fn build_self_item_derived_projection() -> String {
    let mut union_ids: Vec<i64> = Vec::with_capacity(ANTI_HEAL_ITEM_IDS.len() + ANTI_SHIELD_ITEM_IDS.len());
    union_ids.extend_from_slice(ANTI_HEAL_ITEM_IDS);
    union_ids.extend_from_slice(ANTI_SHIELD_ITEM_IDS);

    format!(
        "CASE WHEN {ah} THEN 1 ELSE 0 END AS has_anti_heal, \
         CASE WHEN {ahc} THEN 1 ELSE 0 END AS has_anti_heal_completed, \
         CASE WHEN {as_} THEN 1 ELSE 0 END AS has_anti_shield, \
         CASE WHEN {both} THEN 1 ELSE 0 END AS has_anti_heal_or_shield, \
         {ah_cnt} AS anti_heal_item_count, \
         {as_cnt} AS anti_shield_item_count",
        ah = build_any_slot_in_sql(ANTI_HEAL_ITEM_IDS),
        ahc = build_any_slot_in_sql(ANTI_HEAL_COMPLETED_ITEM_IDS),
        as_ = build_any_slot_in_sql(ANTI_SHIELD_ITEM_IDS),
        both = build_any_slot_in_sql(&union_ids),
        ah_cnt = build_count_slot_in_sql(ANTI_HEAL_ITEM_IDS),
        as_cnt = build_count_slot_in_sql(ANTI_SHIELD_ITEM_IDS),
    )
}

fn build_team_context_cte_sql() -> (&'static str, String) {
    let enemy_cond = "(CASE WHEN r.subteam_id > 0 THEN mp.subteam_id != r.subteam_id ELSE mp.team_id > 0 AND mp.team_id != r.team_id END)";
    let ally_cond = "(CASE WHEN r.subteam_id > 0 THEN mp.subteam_id = r.subteam_id ELSE mp.team_id > 0 AND mp.team_id = r.team_id END)";

    let projection = "COALESCE(ctx.match_participant_count, 1) AS match_participant_count, \
         COALESCE(ctx.enemy_count, 0) AS enemy_count, \
         COALESCE(ctx.enemy_total_heal, 0) AS enemy_total_heal, \
         COALESCE(ctx.enemy_heals_on_teammates, 0) AS enemy_heals_on_teammates, \
         COALESCE(ctx.enemy_shielding_on_teammates, 0) AS enemy_shielding_on_teammates, \
         COALESCE(ctx.enemy_effective_heal_and_shielding, 0) AS enemy_effective_heal_and_shielding, \
         COALESCE(ctx.enemy_damage_self_mitigated, 0) AS enemy_damage_self_mitigated, \
         COALESCE(ctx.enemy_max_heal, 0) AS enemy_max_heal, \
         COALESCE(ctx.enemy_max_effective_heal_and_shielding, 0) AS enemy_max_effective_heal_and_shielding, \
         COALESCE(ctx.enemy_max_shielding_on_teammates, 0) AS enemy_max_shielding_on_teammates, \
         ROUND(CAST(COALESCE(ctx.enemy_total_heal, 0) AS REAL) / MAX(CAST(bg.game_duration AS REAL) / 60.0, 1.0), 1) AS enemy_heal_per_minute, \
         ROUND(CAST(COALESCE(ctx.enemy_effective_heal_and_shielding, 0) AS REAL) / MAX(CAST(bg.game_duration AS REAL) / 60.0, 1.0), 1) AS enemy_effective_heal_and_shielding_per_minute, \
         COALESCE(ctx.enemy_total_damage, 0) AS enemy_total_damage, \
         COALESCE(ctx.enemy_total_damage_taken, 0) AS enemy_total_damage_taken, \
         COALESCE(ctx.enemy_kills, 0) AS enemy_kills, \
         COALESCE(ctx.enemy_deaths, 0) AS enemy_deaths, \
         COALESCE(ctx.enemy_gold_earned, 0) AS enemy_gold_earned, \
         COALESCE(ctx.enemy_time_ccing_others, 0) AS enemy_time_ccing_others, \
         COALESCE(ctx.ally_total_heal, bg.total_heal) AS ally_total_heal, \
         COALESCE(ctx.ally_heals_on_teammates, bg.total_heals_on_teammates) AS ally_heals_on_teammates, \
         COALESCE(ctx.ally_shielding_on_teammates, bg.total_damage_shielded_on_teammates) AS ally_shielding_on_teammates, \
         COALESCE(ctx.ally_effective_heal_and_shielding, bg.effective_heal_and_shielding) AS ally_effective_heal_and_shielding, \
         COALESCE(ctx.ally_kills, bg.kills) AS ally_kills, \
         COALESCE(ctx.ally_total_damage, bg.total_damage_dealt_to_champions) AS ally_total_damage";

    let join_sql = format!(
        "LEFT JOIN (\
            SELECT \
                r.platform_id, \
                r.game_id, \
                r.puuid, \
                COUNT(mp.puuid) AS match_participant_count, \
                SUM(CASE WHEN {ec} THEN 1 ELSE 0 END) AS enemy_count, \
                SUM(CASE WHEN {ec} THEN mp.total_heal ELSE 0 END) AS enemy_total_heal, \
                SUM(CASE WHEN {ec} THEN mp.total_heals_on_teammates ELSE 0 END) AS enemy_heals_on_teammates, \
                SUM(CASE WHEN {ec} THEN mp.total_damage_shielded_on_teammates ELSE 0 END) AS enemy_shielding_on_teammates, \
                SUM(CASE WHEN {ec} THEN mp.effective_heal_and_shielding ELSE 0 END) AS enemy_effective_heal_and_shielding, \
                SUM(CASE WHEN {ec} THEN mp.damage_self_mitigated ELSE 0 END) AS enemy_damage_self_mitigated, \
                MAX(CASE WHEN {ec} THEN mp.total_heal ELSE 0 END) AS enemy_max_heal, \
                MAX(CASE WHEN {ec} THEN mp.effective_heal_and_shielding ELSE 0 END) AS enemy_max_effective_heal_and_shielding, \
                MAX(CASE WHEN {ec} THEN mp.total_damage_shielded_on_teammates ELSE 0 END) AS enemy_max_shielding_on_teammates, \
                SUM(CASE WHEN {ec} THEN mp.total_damage_dealt_to_champions ELSE 0 END) AS enemy_total_damage, \
                SUM(CASE WHEN {ec} THEN mp.total_damage_taken ELSE 0 END) AS enemy_total_damage_taken, \
                SUM(CASE WHEN {ec} THEN mp.kills ELSE 0 END) AS enemy_kills, \
                SUM(CASE WHEN {ec} THEN mp.deaths ELSE 0 END) AS enemy_deaths, \
                SUM(CASE WHEN {ec} THEN mp.gold_earned ELSE 0 END) AS enemy_gold_earned, \
                SUM(CASE WHEN {ec} THEN mp.time_ccing_others ELSE 0 END) AS enemy_time_ccing_others, \
                SUM(CASE WHEN {ac} THEN mp.total_heal ELSE 0 END) AS ally_total_heal, \
                SUM(CASE WHEN {ac} THEN mp.total_heals_on_teammates ELSE 0 END) AS ally_heals_on_teammates, \
                SUM(CASE WHEN {ac} THEN mp.total_damage_shielded_on_teammates ELSE 0 END) AS ally_shielding_on_teammates, \
                SUM(CASE WHEN {ac} THEN mp.effective_heal_and_shielding ELSE 0 END) AS ally_effective_heal_and_shielding, \
                SUM(CASE WHEN {ac} THEN mp.kills ELSE 0 END) AS ally_kills, \
                SUM(CASE WHEN {ac} THEN mp.total_damage_dealt_to_champions ELSE 0 END) AS ally_total_damage \
            FROM RawBaseGames r \
            JOIN match_participants mp \
                ON mp.platform_id = r.platform_id AND mp.game_id = r.game_id \
            GROUP BY r.platform_id, r.game_id, r.puuid\
        ) ctx ON ctx.platform_id = bg.platform_id AND ctx.game_id = bg.game_id AND ctx.puuid = bg.puuid",
        ec = enemy_cond,
        ac = ally_cond,
    );

    (projection, join_sql)
}

fn push_scalar_param(params: &mut Vec<SqlParam>, scalar: &FilterScalar) -> CoreResult<String> {
    match scalar {
        FilterScalar::Bool(b) => {
            params.push(SqlParam::Int(if *b { 1 } else { 0 }));
            Ok(format!("?{}", params.len()))
        }
        FilterScalar::Int(i) => {
            params.push(SqlParam::Int(*i));
            Ok(format!("?{}", params.len()))
        }
        FilterScalar::Float(f) => {
            if !f.is_finite() {
                return Err(CoreError::PluginValidation(
                    "filters.conditions 数值不能为 NaN 或 Infinity".into(),
                ));
            }
            params.push(SqlParam::Float(*f));
            Ok(format!("?{}", params.len()))
        }
        FilterScalar::Text(s) => {
            params.push(SqlParam::Text(s.clone()));
            Ok(format!("?{}", params.len()))
        }
    }
}

fn compile_filter_condition(
    cond: &FilterCondition,
    entity: PluginEntity,
    params: &mut Vec<SqlParam>,
) -> CoreResult<String> {
    if !is_valid_column_for_entity(entity.as_str(), &cond.field) {
        return Err(CoreError::PluginValidation(format!(
            "filters.conditions 字段 '{}' 不存在于实体 '{}' 的允许白名单中",
            cond.field,
            entity.as_str()
        )));
    }
    match cond.op {
        FilterOp::In | FilterOp::NotIn => {
            let list = match &cond.value {
                FilterValue::List(v) => v,
                FilterValue::Scalar(_) => {
                    return Err(CoreError::PluginValidation(format!(
                        "filters.conditions 字段 '{}' 使用 in/not_in 时 value 必须是数组",
                        cond.field
                    )))
                }
            };
            if list.is_empty() || list.len() > MAX_CONDITION_LIST_LEN {
                return Err(CoreError::PluginValidation(format!(
                    "filters.conditions 字段 '{}' 的数组长度必须在 1~{} 之间",
                    cond.field, MAX_CONDITION_LIST_LEN
                )));
            }
            let mut ph = Vec::with_capacity(list.len());
            for item in list {
                ph.push(push_scalar_param(params, item)?);
            }
            let kw = if cond.op == FilterOp::In {
                "IN"
            } else {
                "NOT IN"
            };
            Ok(format!("{} {} ({})", cond.field, kw, ph.join(", ")))
        }
        _ => {
            let scalar = match &cond.value {
                FilterValue::Scalar(s) => s,
                FilterValue::List(_) => {
                    return Err(CoreError::PluginValidation(format!(
                        "filters.conditions 字段 '{}' 使用比较运算符时 value 不能为数组",
                        cond.field
                    )))
                }
            };
            let op_sql = match cond.op {
                FilterOp::Eq => "=",
                FilterOp::Ne => "!=",
                FilterOp::Gt => ">",
                FilterOp::Gte => ">=",
                FilterOp::Lt => "<",
                FilterOp::Lte => "<=",
                FilterOp::In | FilterOp::NotIn => unreachable!(),
            };
            let ph = push_scalar_param(params, scalar)?;
            Ok(format!("{} {} {}", cond.field, op_sql, ph))
        }
    }
}

/// Compile a declarative `PluginDataQuery` into a fully parameterized, injection-proof SQLite query.
pub fn compile_plugin_sql(
    query: &PluginDataQuery,
    target_puuids: &[String],
    global_filters: Option<&GlobalFilters>,
) -> CoreResult<CompiledQuery> {
    if target_puuids.is_empty() {
        return Err(CoreError::InvalidInput("target_puuids 不能为空".into()));
    }
    if query.metrics.is_empty() {
        return Err(CoreError::PluginValidation(
            "dataQuery.metrics 不能为空".into(),
        ));
    }

    let mut params: Vec<SqlParam> = Vec::new();
    let push_int = |params: &mut Vec<SqlParam>, v: i64| -> String {
        params.push(SqlParam::Int(v));
        format!("?{}", params.len())
    };
    let push_text = |params: &mut Vec<SqlParam>, v: String| -> String {
        params.push(SqlParam::Text(v));
        format!("?{}", params.len())
    };

    let filters = query.filters.as_ref();
    let puuid_ph: Vec<String> = target_puuids
        .iter()
        .map(|p| push_text(&mut params, p.clone()))
        .collect();
    let mut inner_where = format!("WHERE puuid IN ({})", puuid_ph.join(", "));

    if let Some(f) = filters {
        match f.match_result {
            Some(MatchResultFilter::Win) => inner_where.push_str(" AND win = 1"),
            Some(MatchResultFilter::Loss) => inner_where.push_str(" AND win = 0"),
            _ => {}
        }
    }

    // Apply globalFilters per dimension when provided, falling back to plugin-local filters
    // on dimensions not overridden by globalFilters.
    let gf_queues: Vec<i64> = global_filters
        .and_then(|gf| gf.queue_id.as_ref())
        .map(|v| v.iter().copied().filter(|&id| id > 0).collect())
        .unwrap_or_default();
    let effective_queues = if !gf_queues.is_empty() {
        gf_queues
    } else {
        filters
            .and_then(|f| f.queue_id.clone())
            .map(|q| q.into_vec().into_iter().filter(|&v| v > 0).collect())
            .unwrap_or_default()
    };
    if !effective_queues.is_empty() {
        let ph: Vec<String> = effective_queues
            .into_iter()
            .map(|v| push_int(&mut params, v))
            .collect();
        inner_where.push_str(&format!(" AND queue_id IN ({})", ph.join(", ")));
    }

    let gf_positions: Vec<String> = global_filters
        .and_then(|gf| gf.position.as_ref())
        .map(|v| {
            v.iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let effective_positions = if !gf_positions.is_empty() {
        gf_positions
    } else {
        filters
            .and_then(|f| f.position.clone())
            .map(|p| {
                p.into_vec()
                    .into_iter()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default()
    };
    if !effective_positions.is_empty() {
        let ph: Vec<String> = effective_positions
            .into_iter()
            .map(|v| push_text(&mut params, v))
            .collect();
        inner_where.push_str(&format!(" AND position IN ({})", ph.join(", ")));
    }

    let gf_champs: Vec<i64> = global_filters
        .and_then(|gf| gf.champion_id.as_ref())
        .map(|v| v.iter().copied().filter(|&id| id > 0).collect())
        .unwrap_or_default();
    let effective_champs = if !gf_champs.is_empty() {
        gf_champs
    } else {
        filters
            .and_then(|f| f.champion_id.clone())
            .map(|c| c.into_vec().into_iter().filter(|&v| v > 0).collect())
            .unwrap_or_default()
    };
    if !effective_champs.is_empty() {
        let ph: Vec<String> = effective_champs
            .into_iter()
            .map(|v| push_int(&mut params, v))
            .collect();
        inner_where.push_str(&format!(" AND champion_id IN ({})", ph.join(", ")));
    }

    if let Some(f) = filters {
        if let Some(min_gc) = f.min_game_creation {
            if min_gc > 0 {
                let ph = push_int(&mut params, min_gc);
                inner_where.push_str(&format!(" AND game_creation >= {}", ph));
            }
        }
        if let Some(max_gc) = f.max_game_creation {
            if max_gc > 0 {
                let ph = push_int(&mut params, max_gc);
                inner_where.push_str(&format!(" AND game_creation <= {}", ph));
            }
        }
    }

    let effective_limit = filters.and_then(|f| f.limit).or(query.limit);
    let limit_clause = match effective_limit {
        Some(n) if n > 0 => format!(" LIMIT {}", n.min(MAX_FILTER_LIMIT)),
        _ => String::new(),
    };

    // Pass 1: validate & compile metrics, groupBy, sortBy, and filter conditions while
    // collecting every referenced column so derived CTEs are emitted lazily on demand.
    let mut referenced_cols: HashSet<String> = HashSet::new();
    let mut selected_outputs: HashSet<String> = HashSet::new();
    let mut select_fields: Vec<String> = Vec::new();

    for m in &query.metrics {
        let sql_target = if let Some(expr) = &m.expression {
            if expr.trim().is_empty() {
                return Err(CoreError::PluginValidation(
                    "metric.expression 不能为空".into(),
                ));
            }
            if m.alias.as_deref().map(str::trim).unwrap_or("").is_empty() {
                return Err(CoreError::PluginValidation(
                    "使用自定义 expression 时必须指定 alias".into(),
                ));
            }
            let (compiled_expr, expr_cols) = compile_safe_expression_with_cols(expr, query.entity)?;
            referenced_cols.extend(expr_cols);
            compiled_expr
        } else if let Some(field) = &m.field {
            if !is_valid_column_for_entity(query.entity.as_str(), field) {
                return Err(CoreError::PluginValidation(format!(
                    "字段 '{}' 不存在于实体 '{}' 的允许白名单中",
                    field,
                    query.entity.as_str()
                )));
            }
            referenced_cols.insert(field.clone());
            field.clone()
        } else {
            return Err(CoreError::PluginValidation(
                "metric 必须提供 field 或 expression 之一".into(),
            ));
        };

        let (alias_sql, output_key) = if let Some(alias) = &m.alias {
            validate_alias(alias)?;
            (format!(" AS {}", quote_ident(alias)), alias.clone())
        } else if let Some(field) = &m.field {
            (format!(" AS {}", quote_ident(field)), field.clone())
        } else {
            return Err(CoreError::PluginValidation("metric 缺少有效输出名".into()));
        };

        selected_outputs.insert(output_key);

        let is_distinct = m.distinct.unwrap_or(false);
        let expr_sql = match m.aggregate {
            Some(agg) => {
                if is_distinct {
                    if !matches!(agg, AggregateFn::Count | AggregateFn::Sum | AggregateFn::Avg) {
                        return Err(CoreError::PluginValidation(
                            "metric.distinct 仅支持与 count / sum / avg 聚合配合使用".into(),
                        ));
                    }
                    format!("{}(DISTINCT {}){}", agg.sql_name(), sql_target, alias_sql)
                } else {
                    format!("{}({}){}", agg.sql_name(), sql_target, alias_sql)
                }
            }
            None => {
                if is_distinct {
                    return Err(CoreError::PluginValidation(
                        "metric.distinct 必须配合 aggregate (如 count) 使用".into(),
                    ));
                }
                format!("({}){}", sql_target, alias_sql)
            }
        };
        select_fields.push(expr_sql);
    }

    let mut validated_group_by: Vec<String> = Vec::new();
    if let Some(groups) = &query.group_by {
        for dim in groups {
            if !is_valid_column_for_entity(query.entity.as_str(), dim) {
                return Err(CoreError::PluginValidation(format!(
                    "groupBy 字段 '{}' 不在实体 '{}' 的白名单中",
                    dim,
                    query.entity.as_str()
                )));
            }
            referenced_cols.insert(dim.clone());
            if !selected_outputs.contains(dim) {
                select_fields.push(dim.clone());
                selected_outputs.insert(dim.clone());
            }
            validated_group_by.push(dim.clone());
        }
    }

    let mut outer_where: Vec<String> = Vec::new();
    if let Some(f) = filters {
        if query.entity == PluginEntity::MatchAugments {
            if let Some(aids) = &f.augment_id {
                let valid: Vec<i64> = aids
                    .clone()
                    .into_vec()
                    .into_iter()
                    .filter(|&v| v > 0)
                    .collect();
                if !valid.is_empty() {
                    let ph: Vec<String> = valid
                        .into_iter()
                        .map(|v| push_int(&mut params, v))
                        .collect();
                    outer_where.push(format!("augment_id IN ({})", ph.join(", ")));
                }
            }
        }
        if query.entity == PluginEntity::MatchItems {
            if let Some(iids) = &f.item_id {
                let valid: Vec<i64> = iids
                    .clone()
                    .into_vec()
                    .into_iter()
                    .filter(|&v| v > 0)
                    .collect();
                if !valid.is_empty() {
                    let ph: Vec<String> = valid
                        .into_iter()
                        .map(|v| push_int(&mut params, v))
                        .collect();
                    outer_where.push(format!("item_id IN ({})", ph.join(", ")));
                }
            }
        }
        if let Some(conds) = &f.conditions {
            if conds.len() > MAX_FILTER_CONDITIONS {
                return Err(CoreError::PluginValidation(format!(
                    "filters.conditions 条件数量超过上限 ({})",
                    MAX_FILTER_CONDITIONS
                )));
            }
            for cond in conds {
                referenced_cols.insert(cond.field.clone());
                let clause = compile_filter_condition(cond, query.entity, &mut params)?;
                outer_where.push(clause);
            }
        }
    }

    if let Some(sort) = &query.sort_by {
        let is_selected = selected_outputs.contains(&sort.field);
        let is_whitelisted_col = is_valid_column_for_entity(query.entity.as_str(), &sort.field);
        if !is_selected && !is_whitelisted_col {
            return Err(CoreError::PluginValidation(format!(
                "sortBy.field '{}' 既不是已声明的指标别名，也不是实体 '{}' 的合法字段",
                sort.field,
                query.entity.as_str()
            )));
        }
        if !is_selected && is_whitelisted_col {
            referenced_cols.insert(sort.field.clone());
        }
    }

    let needs_team_context = referenced_cols.iter().any(|c| is_team_context_column(c));
    let needs_self_item_derived = query.entity == PluginEntity::MatchGames
        && referenced_cols
            .iter()
            .any(|c| is_self_item_derived_column(c));

    let raw_base_sql = format!(
        "SELECT * FROM match_participants {} ORDER BY game_creation DESC{}",
        inner_where, limit_clause
    );

    let base_cte = if needs_team_context || needs_self_item_derived {
        let mut extra_projs: Vec<String> = Vec::new();
        if needs_self_item_derived {
            extra_projs.push(build_self_item_derived_projection());
        }
        let join_clause = if needs_team_context {
            let (team_proj, team_join) = build_team_context_cte_sql();
            extra_projs.push(team_proj.to_string());
            team_join
        } else {
            String::new()
        };
        format!(
            "RawBaseGames AS ({raw}), BaseGames AS (SELECT bg.*, {projs} FROM RawBaseGames bg {join} ORDER BY bg.game_creation DESC)",
            raw = raw_base_sql,
            projs = extra_projs.join(", "),
            join = join_clause,
        )
    } else {
        format!("BaseGames AS ({})", raw_base_sql)
    };

    let team_ctx_passthrough = if needs_team_context {
        format!(", {}", TEAM_CONTEXT_COLUMNS.join(", "))
    } else {
        String::new()
    };

    let (cte_definition, target_table) = match query.entity {
        PluginEntity::MatchItems => {
            let ah_list = format_id_list(ANTI_HEAL_ITEM_IDS);
            let ahc_list = format_id_list(ANTI_HEAL_COMPLETED_ITEM_IDS);
            let as_list = format_id_list(ANTI_SHIELD_ITEM_IDS);
            let mut both_ids =
                Vec::with_capacity(ANTI_HEAL_ITEM_IDS.len() + ANTI_SHIELD_ITEM_IDS.len());
            both_ids.extend_from_slice(ANTI_HEAL_ITEM_IDS);
            both_ids.extend_from_slice(ANTI_SHIELD_ITEM_IDS);
            let both_list = format_id_list(&both_ids);

            let branches: Vec<String> = (0..=6)
                .map(|slot| {
                    format!(
                        "SELECT platform_id, game_id, puuid, team_id, item{s} AS item_id, {s} AS slot, \
                         win, game_creation, game_duration, champion_id, queue_id, position, \
                         CASE WHEN item{s} IN ({ah}) THEN 1 ELSE 0 END AS item_is_anti_heal, \
                         CASE WHEN item{s} IN ({ahc}) THEN 1 ELSE 0 END AS item_is_anti_heal_completed, \
                         CASE WHEN item{s} IN ({as_}) THEN 1 ELSE 0 END AS item_is_anti_shield, \
                         CASE WHEN item{s} IN ({both}) THEN 1 ELSE 0 END AS item_is_anti_heal_or_shield\
                         {ctx} FROM BaseGames WHERE item{s} > 0",
                        s = slot,
                        ah = ah_list,
                        ahc = ahc_list,
                        as_ = as_list,
                        both = both_list,
                        ctx = team_ctx_passthrough,
                    )
                })
                .collect();

            (
                format!(
                    "WITH {base}, UnpivotedItems AS ({branches})",
                    base = base_cte,
                    branches = branches.join(" UNION ALL "),
                ),
                "UnpivotedItems",
            )
        }
        PluginEntity::MatchAugments => {
            let branches: Vec<String> = (1..=6)
                .map(|slot| {
                    format!(
                        "SELECT platform_id, game_id, puuid, team_id, player_augment_{s} AS augment_id, {s} AS slot, \
                         win, game_creation, game_duration, champion_id, queue_id, position\
                         {ctx} FROM BaseGames WHERE player_augment_{s} > 0",
                        s = slot,
                        ctx = team_ctx_passthrough,
                    )
                })
                .collect();

            (
                format!(
                    "WITH {base}, UnpivotedAugments AS ({branches})",
                    base = base_cte,
                    branches = branches.join(" UNION ALL "),
                ),
                "UnpivotedAugments",
            )
        }
        PluginEntity::MatchGames => (format!("WITH {}", base_cte), "BaseGames"),
    };

    let mut final_sql = format!(
        "{} SELECT {} FROM {}",
        cte_definition,
        select_fields.join(", "),
        target_table
    );

    if !outer_where.is_empty() {
        final_sql.push_str(&format!(" WHERE {}", outer_where.join(" AND ")));
    }

    if !validated_group_by.is_empty() {
        final_sql.push_str(&format!(" GROUP BY {}", validated_group_by.join(", ")));
    }

    if let Some(sort) = &query.sort_by {
        let is_selected = selected_outputs.contains(&sort.field);
        let sort_ident = if is_selected {
            quote_ident(&sort.field)
        } else {
            sort.field.clone()
        };
        final_sql.push_str(&format!(
            " ORDER BY {} {}",
            sort_ident,
            sort.direction.sql_name()
        ));
    }

    if let Some(out_limit) = query.output_limit {
        if out_limit > 0 {
            final_sql.push_str(&format!(" LIMIT {}", out_limit.min(MAX_OUTPUT_LIMIT)));
        }
    }

    Ok(CompiledQuery {
        sql: final_sql,
        params,
    })
}

/// Full structural & security validation for a complete `PluginConfig` (useful for
/// workshop import, Hub sync, and AI self-repair loops).
pub fn validate_plugin_config(config: &PluginConfig) -> ValidationReport {
    let mut errors = Vec::new();

    if config
        .manifest
        .get("id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or("")
        .is_empty()
    {
        errors.push("manifest.id 不能为空".into());
    }
    if config
        .manifest
        .get("name")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or("")
        .is_empty()
    {
        errors.push("manifest.name 不能为空".into());
    }

    let valid_viz_types = ["line", "bar", "radar", "scatter", "pie", "stat-card", "list"];
    match config.visualization.get("type").and_then(|v| v.as_str()) {
        Some(t) if valid_viz_types.contains(&t) => {}
        other => errors.push(format!(
            "visualization.type 非法 ({:?})，允许值: {:?}",
            other, valid_viz_types
        )),
    }

    if let Some(cm) = config.visualization.get("compareMode").and_then(|v| v.as_str()) {
        if cm != "overlay" && cm != "aggregate" {
            errors.push(format!(
                "visualization.compareMode 必须为 'overlay' 或 'aggregate'，当前为 '{}'",
                cm
            ));
        }
    }

    let compiled_sql_preview = match compile_plugin_sql(
        &config.data_query,
        &["dry-run-puuid".to_string()],
        None,
    ) {
        Ok(c) => Some(c.sql),
        Err(e) => {
            errors.push(e.to_string());
            None
        }
    };

    ValidationReport {
        valid: errors.is_empty(),
        errors,
        compiled_sql_preview,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiles_unicode_aliases_safely() {
        let raw = r#"{
            "entity": "match_games",
            "filters": { "limit": 20 },
            "metrics": [
                { "field": "kda", "aggregate": "avg", "alias": "战斗" },
                { "field": "gold_per_minute", "aggregate": "avg", "alias": "发育" }
            ]
        }"#;
        let query: PluginDataQuery = serde_json::from_str(raw).unwrap();
        let compiled = compile_plugin_sql(&query, &["p1".into()], None).unwrap();
        assert!(compiled.sql.contains(r#"AVG(kda) AS "战斗""#));
        assert!(compiled.sql.contains(r#"AVG(gold_per_minute) AS "发育""#));
    }

    #[test]
    fn compiles_safe_expressions() {
        let sql = compile_safe_expression(
            "CAST(physical_damage_dealt AS REAL) / MAX(game_duration / 60.0, 1)",
            PluginEntity::MatchGames,
        )
        .unwrap();
        assert_eq!(
            sql,
            "(CAST(physical_damage_dealt AS REAL) / MAX((game_duration / 60.0), 1))"
        );
    }

    #[test]
    fn blocks_sql_injection_in_every_field() {
        // 1. Injection in metric.field
        let bad_field: PluginDataQuery = serde_json::from_str(
            r#"{
                "metrics": [{ "field": "kills); DROP TABLE matches; --", "alias": "x" }]
            }"#,
        )
        .unwrap();
        assert!(compile_plugin_sql(&bad_field, &["p1".into()], None).is_err());

        // 2. Injection in metric.alias
        let bad_alias: PluginDataQuery = serde_json::from_str(
            r#"{
                "metrics": [{ "field": "kills", "alias": "x FROM matches; DROP TABLE matches--" }]
            }"#,
        )
        .unwrap();
        assert!(compile_plugin_sql(&bad_alias, &["p1".into()], None).is_err());

        // 3. Injection in groupBy
        let bad_group: PluginDataQuery = serde_json::from_str(
            r#"{
                "groupBy": ["champion_id; DELETE FROM matches"],
                "metrics": [{ "field": "kills", "aggregate": "avg", "alias": "avg_k" }]
            }"#,
        )
        .unwrap();
        assert!(compile_plugin_sql(&bad_group, &["p1".into()], None).is_err());

        // 4. Injection in sortBy.field
        let bad_sort: PluginDataQuery = serde_json::from_str(
            r#"{
                "metrics": [{ "field": "kills", "aggregate": "avg", "alias": "avg_k" }],
                "sortBy": { "field": "avg_k; DROP TABLE matches", "direction": "DESC" }
            }"#,
        )
        .unwrap();
        assert!(compile_plugin_sql(&bad_sort, &["p1".into()], None).is_err());

        // 5. Injection in expression (subquery / unknown func)
        assert!(compile_safe_expression("(SELECT 1)", PluginEntity::MatchGames).is_err());
        assert!(compile_safe_expression("sqlite_version()", PluginEntity::MatchGames).is_err());
        assert!(compile_safe_expression("kills + 1; DROP TABLE matches", PluginEntity::MatchGames).is_err());
        assert!(compile_safe_expression("CASE WHEN (SELECT 1) = 1 THEN 1 ELSE 0 END", PluginEntity::MatchGames).is_err());
        assert!(compile_safe_expression("CASE WHEN enemy_total_heal > 0 THEN 'injected' ELSE 0 END", PluginEntity::MatchGames).is_err());

        // 6. Injection in filters.conditions field
        let bad_cond: PluginDataQuery = serde_json::from_str(
            r#"{
                "filters": { "conditions": [{ "field": "kills; DROP TABLE matches", "op": ">=", "value": 1 }] },
                "metrics": [{ "field": "kills", "aggregate": "avg", "alias": "avg_k" }]
            }"#,
        )
        .unwrap();
        assert!(compile_plugin_sql(&bad_cond, &["p1".into()], None).is_err());
    }

    #[test]
    fn compiles_enemy_context_case_when_conditions_and_ergonomic_aliases() {
        // 1. CASE WHEN + enemy_total_heal + has_anti_heal + COUNT(DISTINCT game_id) + ergonomic aliases
        let raw = r#"{
            "entity": "match_games",
            "limit": 100,
            "filters": {
                "queueIds": [2400],
                "conditions": [
                    { "field": "match_participant_count", "op": ">=", "value": 10 }
                ]
            },
            "metrics": [
                { "field": "game_id", "aggregation": "count", "distinct": true, "label": "games" },
                { "expression": "CASE WHEN enemy_total_heal >= 60000 THEN has_anti_heal * 100.0 ELSE NULL END", "aggregate": "avg", "alias": "hi_heal_ah_rate" },
                { "field": "has_anti_shield", "aggregate": "sum", "alias": "anti_shield_games" }
            ]
        }"#;
        let query: PluginDataQuery = serde_json::from_str(raw).unwrap();
        let compiled = compile_plugin_sql(&query, &["p1".into()], None).unwrap();
        assert!(compiled.sql.contains("RawBaseGames AS"));
        assert!(compiled.sql.contains("LIMIT 100"));
        assert!(compiled.sql.contains("enemy_total_heal"));
        assert!(compiled.sql.contains("has_anti_heal"));
        assert!(compiled.sql.contains(r#"COUNT(DISTINCT game_id) AS "games""#));
        assert!(compiled.sql.contains("match_participant_count >= ?"));

        // 2. Array shorthand filters on match_items with slot and game_id
        let item_raw = r#"{
            "entity": "match_items",
            "limit": 100,
            "filters": [
                { "field": "slot", "op": "<=", "value": 5 },
                { "field": "item_id", "op": "in", "value": [3033, 3165, 6695] }
            ],
            "groupBy": ["item_id"],
            "metrics": [
                { "field": "game_id", "aggregate": "count", "distinct": true, "alias": "matched_games" }
            ]
        }"#;
        let item_q: PluginDataQuery = serde_json::from_str(item_raw).unwrap();
        let item_compiled = compile_plugin_sql(&item_q, &["p1".into()], None).unwrap();
        assert!(item_compiled.sql.contains("slot <= ?"));
        assert!(item_compiled.sql.contains("item_id IN ("));
        assert!(!item_compiled.sql.contains("RawBaseGames")); // no enemy_* referenced -> fast path!
    }
}
