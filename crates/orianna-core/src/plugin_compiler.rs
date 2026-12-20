//! Hardened, AST-based Plugin SQL Compiler & Structural Validator.
//!
//! Eliminates all raw string interpolation SQL injection surfaces from v1.1:
//! - Entity, aggregate, sort direction, and match result are strict enums.
//! - Column names are verified against per-entity whitelists from `metrics.rs`.
//! - Custom `expression` formulas are parsed by a recursive-descent arithmetic/function
//!   parser and re-emitted canonically from the AST.
//! - Aliases (including Unicode like Chinese labels) are character-validated and safely quoted.
//! - All filter values use SQLite bound parameters (`?1`, `?2`, ...).

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::HashSet;

use crate::error::{CoreError, CoreResult};
use crate::metrics::is_valid_column_for_entity;

pub const MAX_FILTER_LIMIT: u32 = 2000;
pub const MAX_OUTPUT_LIMIT: u32 = 500;
pub const MAX_EXPRESSION_LEN: usize = 512;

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

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PluginFilters {
    pub limit: Option<u32>,
    pub match_result: Option<MatchResultFilter>,
    pub queue_id: Option<OneOrMany<i64>>,
    pub champion_id: Option<OneOrMany<i64>>,
    pub position: Option<OneOrMany<String>>,
    pub augment_id: Option<OneOrMany<i64>>,
    pub item_id: Option<OneOrMany<i64>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginMetric {
    pub field: Option<String>,
    pub expression: Option<String>,
    pub aggregate: Option<AggregateFn>,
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
    #[serde(default)]
    pub filters: Option<PluginFilters>,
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
                "别名 '{}' 包含非法字符 '{}'",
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
    Number(String),
    Column(String),
    UnaryNeg(Box<ExprAst>),
    Binary {
        op: char,
        lhs: Box<ExprAst>,
        rhs: Box<ExprAst>,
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
            ExprAst::Number(n) => n.clone(),
            ExprAst::Column(c) => c.clone(),
            ExprAst::UnaryNeg(inner) => format!("(-({}))", inner.to_sql()),
            ExprAst::Binary { op, lhs, rhs } => {
                format!("({} {} {})", lhs.to_sql(), op, rhs.to_sql())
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
    entity: &'a str,
}

impl<'a> ExprParser<'a> {
    fn new(tokens: Vec<Token>, entity: &'a str) -> Self {
        Self {
            tokens,
            pos: 0,
            entity,
        }
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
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

    fn parse(mut self) -> CoreResult<ExprAst> {
        let ast = self.parse_additive()?;
        if self.pos < self.tokens.len() {
            return Err(CoreError::ExpressionParse(format!(
                "公式末尾存在多余标记: {:?}",
                self.tokens[self.pos]
            )));
        }
        Ok(ast)
    }

    fn parse_additive(&mut self) -> CoreResult<ExprAst> {
        let mut lhs = self.parse_multiplicative()?;
        while let Some(tok) = self.peek() {
            let op = match tok {
                Token::Plus => '+',
                Token::Minus => '-',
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
                Token::Star => '*',
                Token::Slash => '/',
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
            let inner = self.parse_unary()?;
            return Ok(ExprAst::UnaryNeg(Box::new(inner)));
        }
        if matches!(self.peek(), Some(Token::Plus)) {
            self.next();
            return self.parse_unary();
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> CoreResult<ExprAst> {
        match self.next() {
            Some(Token::Number(n)) => Ok(ExprAst::Number(n)),
            Some(Token::LParen) => {
                let expr = self.parse_additive()?;
                if !matches!(self.next(), Some(Token::RParen)) {
                    return Err(CoreError::ExpressionParse("缺少右括号 ')'".into()));
                }
                Ok(expr)
            }
            Some(Token::Ident(name)) => {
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
        let upper = raw_name.to_ascii_uppercase();
        if upper == "CAST" {
            let expr = self.parse_additive()?;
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
                args.push(self.parse_additive()?);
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
    let tokens = tokenize_expression(expr)?;
    let parser = ExprParser::new(tokens, entity.as_str());
    let ast = parser.parse()?;
    Ok(ast.to_sql())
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

    let limit_clause = match filters.and_then(|f| f.limit) {
        Some(n) if n > 0 => format!(" LIMIT {}", n.min(MAX_FILTER_LIMIT)),
        _ => String::new(),
    };

    let base_table_query = format!(
        "SELECT * FROM match_participants {} ORDER BY game_creation DESC{}",
        inner_where, limit_clause
    );

    let (cte_definition, target_table) = match query.entity {
        PluginEntity::MatchItems => (
            format!(
                "WITH BaseGames AS ({base}), \
                 UnpivotedItems AS (\
                    SELECT puuid, item0 AS item_id, win, game_creation, champion_id, queue_id, position FROM BaseGames WHERE item0 > 0 \
                    UNION ALL SELECT puuid, item1 AS item_id, win, game_creation, champion_id, queue_id, position FROM BaseGames WHERE item1 > 0 \
                    UNION ALL SELECT puuid, item2 AS item_id, win, game_creation, champion_id, queue_id, position FROM BaseGames WHERE item2 > 0 \
                    UNION ALL SELECT puuid, item3 AS item_id, win, game_creation, champion_id, queue_id, position FROM BaseGames WHERE item3 > 0 \
                    UNION ALL SELECT puuid, item4 AS item_id, win, game_creation, champion_id, queue_id, position FROM BaseGames WHERE item4 > 0 \
                    UNION ALL SELECT puuid, item5 AS item_id, win, game_creation, champion_id, queue_id, position FROM BaseGames WHERE item5 > 0 \
                    UNION ALL SELECT puuid, item6 AS item_id, win, game_creation, champion_id, queue_id, position FROM BaseGames WHERE item6 > 0\
                 )",
                base = base_table_query
            ),
            "UnpivotedItems",
        ),
        PluginEntity::MatchAugments => (
            format!(
                "WITH BaseGames AS ({base}), \
                 UnpivotedAugments AS (\
                    SELECT puuid, player_augment_1 AS augment_id, win, game_creation, champion_id, queue_id, position FROM BaseGames WHERE player_augment_1 > 0 \
                    UNION ALL SELECT puuid, player_augment_2 AS augment_id, win, game_creation, champion_id, queue_id, position FROM BaseGames WHERE player_augment_2 > 0 \
                    UNION ALL SELECT puuid, player_augment_3 AS augment_id, win, game_creation, champion_id, queue_id, position FROM BaseGames WHERE player_augment_3 > 0 \
                    UNION ALL SELECT puuid, player_augment_4 AS augment_id, win, game_creation, champion_id, queue_id, position FROM BaseGames WHERE player_augment_4 > 0 \
                    UNION ALL SELECT puuid, player_augment_5 AS augment_id, win, game_creation, champion_id, queue_id, position FROM BaseGames WHERE player_augment_5 > 0 \
                    UNION ALL SELECT puuid, player_augment_6 AS augment_id, win, game_creation, champion_id, queue_id, position FROM BaseGames WHERE player_augment_6 > 0\
                 )",
                base = base_table_query
            ),
            "UnpivotedAugments",
        ),
        PluginEntity::MatchGames => (
            format!("WITH BaseGames AS ({})", base_table_query),
            "BaseGames",
        ),
    };

    let mut selected_outputs: HashSet<String> = HashSet::new();
    let mut select_fields: Vec<String> = Vec::new();

    for m in &query.metrics {
        let sql_target = if let Some(expr) = &m.expression {
            if expr.trim().is_empty() {
                return Err(CoreError::PluginValidation("metric.expression 不能为空".into()));
            }
            if m.alias.as_deref().map(str::trim).unwrap_or("").is_empty() {
                return Err(CoreError::PluginValidation(
                    "使用自定义 expression 时必须指定 alias".into(),
                ));
            }
            compile_safe_expression(expr, query.entity)?
        } else if let Some(field) = &m.field {
            if !is_valid_column_for_entity(query.entity.as_str(), field) {
                return Err(CoreError::PluginValidation(format!(
                    "字段 '{}' 不存在于实体 '{}' 的允许白名单中",
                    field,
                    query.entity.as_str()
                )));
            }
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

        let expr_sql = match m.aggregate {
            Some(agg) => format!("{}({}){}", agg.sql_name(), sql_target, alias_sql),
            None => format!("({}){}", sql_target, alias_sql),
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
            if !selected_outputs.contains(dim) {
                select_fields.push(dim.clone());
                selected_outputs.insert(dim.clone());
            }
            validated_group_by.push(dim.clone());
        }
    }

    let mut final_sql = format!(
        "{} SELECT {} FROM {}",
        cte_definition,
        select_fields.join(", "),
        target_table
    );

    let mut outer_where: Vec<String> = Vec::new();
    if let Some(f) = filters {
        if query.entity == PluginEntity::MatchAugments {
            if let Some(aids) = &f.augment_id {
                let valid: Vec<i64> = aids.clone().into_vec().into_iter().filter(|&v| v > 0).collect();
                if !valid.is_empty() {
                    let ph: Vec<String> = valid.into_iter().map(|v| push_int(&mut params, v)).collect();
                    outer_where.push(format!("augment_id IN ({})", ph.join(", ")));
                }
            }
        }
        if query.entity == PluginEntity::MatchItems {
            if let Some(iids) = &f.item_id {
                let valid: Vec<i64> = iids.clone().into_vec().into_iter().filter(|&v| v > 0).collect();
                if !valid.is_empty() {
                    let ph: Vec<String> = valid.into_iter().map(|v| push_int(&mut params, v)).collect();
                    outer_where.push(format!("item_id IN ({})", ph.join(", ")));
                }
            }
        }
    }

    if !outer_where.is_empty() {
        final_sql.push_str(&format!(" WHERE {}", outer_where.join(" AND ")));
    }

    if !validated_group_by.is_empty() {
        final_sql.push_str(&format!(" GROUP BY {}", validated_group_by.join(", ")));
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
    }
}
