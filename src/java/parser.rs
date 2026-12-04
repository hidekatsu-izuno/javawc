use super::{JavaVersion, ParseOptions, SyntaxKind, SyntaxNode, Token, TokenKind};
use JavaVersion::*;
use SyntaxKind::*;
use peg::{Parse, ParseElem, RuleResult};

pub(crate) fn parse(
    tokens: &[Token],
    options: ParseOptions,
) -> Result<SyntaxNode, peg::error::ParseError<usize>> {
    java::compilation_unit(&TokenInput(tokens), options)
}

struct TokenInput<'a>(&'a [Token]);

impl Parse for TokenInput<'_> {
    type PositionRepr = usize;

    fn start(&self) -> usize {
        0
    }
    fn is_eof(&self, pos: usize) -> bool {
        self.0.is_eof(pos)
    }
    fn position_repr(&self, pos: usize) -> usize {
        pos
    }
}

impl<'a> ParseElem<'a> for TokenInput<'_> {
    type Element = &'a Token;

    fn parse_elem(&'a self, pos: usize) -> RuleResult<Self::Element> {
        match self.0.get(pos) {
            Some(token) => RuleResult::Matched(pos + 1, token),
            None => RuleResult::Failed,
        }
    }
}

fn identifier(token: &Token, version: JavaVersion) -> bool {
    token.kind == TokenKind::Word
        && match token.text.as_ref() {
            "_" => version == Java8,
            "abstract" | "assert" | "boolean" | "break" | "byte" | "case" | "catch" | "char"
            | "class" | "const" | "continue" | "default" | "do" | "double" | "else" | "enum"
            | "extends" | "final" | "finally" | "float" | "for" | "goto" | "if" | "implements"
            | "import" | "instanceof" | "int" | "interface" | "long" | "native" | "new"
            | "package" | "private" | "protected" | "public" | "return" | "short" | "static"
            | "strictfp" | "super" | "switch" | "synchronized" | "this" | "throw" | "throws"
            | "transient" | "try" | "void" | "volatile" | "while" | "true" | "false" | "null" => {
                false
            }
            _ => true,
        }
}

fn type_identifier(token: &Token, version: JavaVersion) -> bool {
    identifier(token, version)
        && (version < Java11 || token.text.as_ref() != "var")
        && (version < Java17
            || !matches!(
                token.text.as_ref(),
                "yield" | "record" | "sealed" | "permits"
            ))
}

fn list(parts: impl IntoIterator<Item = Vec<SyntaxNode>>) -> Vec<SyntaxNode> {
    parts.into_iter().flatten().collect()
}

fn extend_node(
    left: SyntaxNode,
    kind: SyntaxKind,
    end: usize,
    mut rest: Vec<SyntaxNode>,
) -> SyntaxNode {
    let start = left.tokens.start;
    let mut children = Vec::with_capacity(rest.len() + 1);
    children.push(left);
    children.append(&mut rest);
    SyntaxNode::new(kind, start..end, children)
}

fn binary(left: SyntaxNode, right: SyntaxNode) -> SyntaxNode {
    let end = right.tokens.end;
    extend_node(left, Binary, end, vec![right])
}

fn assignment_target(node: &SyntaxNode) -> bool {
    matches!(node.kind, Name | MemberAccess | ArrayAccess)
}

peg::parser! {
    grammar java<'source>(options: ParseOptions) for TokenInput<'source> {
        pub rule compilation_unit() -> SyntaxNode
            = unit:(modular_unit() / ordinary_unit() / compact_unit()) { unit }

        rule n(kind: SyntaxKind, body: rule<Vec<SyntaxNode>>) -> SyntaxNode
            = start:position!() children:body() end:position!() { SyntaxNode::new(kind, start..end, children) }

        rule t(text: &'static str)
            = quiet!{ [token if token.text.as_ref() == text] } / expected!(text)
        rule end() = ![_] / expected!("end of file")
        rule since(version: JavaVersion, feature: &'static str)
            = {? if options.version >= version { Ok(()) } else { Err(feature) } }
        rule check(condition: bool)
            = quiet!{ {? if condition { Ok(()) } else { Err("condition") } } }
        rule preview()
            = {? if options.enable_preview { Ok(()) } else { Err("Java 25 preview enabled") } }
        rule adjacent()
            = #{|input, pos| {
                match (pos.checked_sub(1).and_then(|p| input.0.get(p)), input.0.get(pos)) {
                    (Some(prev), Some(next)) if prev.span.end == next.span.start => RuleResult::Matched(pos, ()),
                    _ => RuleResult::Failed,
                }
            }}
        rule id()
            = quiet!{ [token if identifier(token, options.version)] } / expected!("identifier")
        rule type_id()
            = quiet!{ [token if type_identifier(token, options.version)] } / expected!("type identifier")
        rule qualified_name() = id() (t(".") id())*
        rule type_name() = (id() t(".") &id())* type_id()
        rule unnamed() = since(Java25, "Java 25 for unnamed variables and patterns") t("_")

        rule ordinary_unit() -> SyntaxNode = n(OrdinaryUnit, <
            head:package_decl()? imports:import_decl()* declarations:top_level()* end()
            { head.into_iter().chain(imports).chain(declarations).collect() }
        >)
        rule modular_unit() -> SyntaxNode = n(ModularUnit, <
            imports:import_decl()* module:module_decl() end()
            { imports.into_iter().chain([module]).collect() }
        >)
        rule compact_unit() -> SyntaxNode = n(CompactUnit, <
            since(Java25, "Java 25 for compact source files")
            imports:import_decl()* members:class_member()+ end()
            {? if members.iter().any(|member| member.kind == Method) {
                Ok(imports.into_iter().chain(members).collect())
            } else { Err("a method declaration in the compact compilation unit") } }
        >)
        rule package_decl() -> SyntaxNode = n(Package, <
            annotations:annotation()* t("package") qualified_name() t(";") { annotations }
        >)
        rule import_decl() -> SyntaxNode
            = n(ModuleImport, <
                t("import") t("module") since(Java25, "Java 25 for module imports") qualified_name() t(";") { vec![] }
            >)
            / n(Import, <t("import") t("static")? qualified_name() (t(".") t("*"))? t(";") { vec![] }>)

        rule module_decl() -> SyntaxNode = n(Module, <
            annotations:annotation()* t("open")? t("module") since(Java11, "Java 11 or later for module declarations")
            qualified_name() t("{") directives:module_directive()* t("}")
            { annotations.into_iter().chain(directives).collect() }
        >)
        rule module_directive() -> SyntaxNode = n(ModuleDirective, <
            (t("requires") (t("static") / t("transitive") &(id() / t("static")))* qualified_name()
            / (t("exports") / t("opens")) qualified_name() (t("to") (qualified_name() ++ t(",")))?
            / t("uses") type_name()
            / t("provides") type_name() t("with") (type_name() ++ t(","))) t(";") { vec![] }
        >)
        rule top_level() -> SyntaxNode = type_declaration() / n(Empty, <t(";") { vec![] }>)

        rule sealed_modifier()
            = since(Java17, "Java 17 or later for sealed types")
              (t("sealed") / t("non") adjacent() t("-") adjacent() t("sealed"))
        rule permits()
            = t("permits") since(Java17, "Java 17 or later for sealed types") (type_name() ++ t(","))

        rule type_declaration() -> SyntaxNode
            = start:position!() modifiers:declaration_modifiers()
              definition:(class_decl() / interface_decl() / annotation_decl() / enum_decl() / record_decl())
              {
                 SyntaxNode::new(definition.kind, start..definition.tokens.end,
                     modifiers.into_iter().chain(definition.children).collect())
              }

        rule declaration_modifiers() -> Vec<SyntaxNode>
            = values:(value:annotation() { Some(value) }
                / (t("public") / t("protected") / t("private") / t("abstract") / t("static") / t("final")
                    / t("strictfp") / sealed_modifier()) { None }
              )* { values.into_iter().flatten().collect() }

        rule class_decl() -> SyntaxNode = n(Class, <
            t("class") type_id() generics:type_parameters()? parent:(t("extends") value:class_type() { value })?
            implemented:implements()? permits()? members:class_body()
            { generics.into_iter().flatten().chain(parent).chain(implemented.into_iter().flatten()).chain(members).collect() }
        >)
        rule interface_decl() -> SyntaxNode = n(Interface, <
            t("interface") type_id() generics:type_parameters()?
            parents:(t("extends") bases:(class_type() ++ t(",")) { bases })? permits()?
            t("{") members:interface_member()* t("}")
            { list([generics.unwrap_or_default(), parents.unwrap_or_default(), members]) }
        >)
        rule annotation_decl() -> SyntaxNode = n(AnnotationInterface, <
            t("@") t("interface") type_id() t("{") members:annotation_member()* t("}") { members }
        >)
        rule enum_decl() -> SyntaxNode = n(Enum, <
            t("enum") type_id() implemented:implements()?
            t("{") values:(enum_constant() ** t(",")) t(",")?
            members:(t(";") values:class_body_item()* { values })? t("}")
            { list([implemented.unwrap_or_default(), values, members.unwrap_or_default()]) }
        >)
        rule enum_constant() -> SyntaxNode = n(EnumConstant, <
            annotations:annotation()* id() args:arguments()? members:class_body()?
            { list([annotations, args.unwrap_or_default(), members.unwrap_or_default()]) }
        >)
        rule record_decl() -> SyntaxNode = n(Record, <
            t("record") since(Java17, "Java 17 or later for records") type_id() generics:type_parameters()?
            t("(") components:(record_component() ** t(",")) t(")") implemented:implements()?
            t("{") members:(compact_constructor() / class_body_item())* t("}")
            { list([generics.unwrap_or_default(), components, implemented.unwrap_or_default(), members]) }
        >)
        rule record_component() -> SyntaxNode = n(RecordComponent, <
            annot:annotation()* ty:java_type()
            (t("...") id() &t(")") / annotation()+ t("...") id() &t(")") / id())
            { annot.into_iter().chain([ty]).collect() }
        >)
        rule implements() -> Vec<SyntaxNode>
            = t("implements") values:(class_type() ++ t(",")) { values }
        rule class_body() -> Vec<SyntaxNode> = t("{") values:class_body_item()* t("}") { values }
        rule class_member() -> SyntaxNode = top_level() / method_or_field(false)
        rule class_body_item() -> SyntaxNode = class_member() / constructor() / initializer()
        rule interface_member() -> SyntaxNode = top_level() / method_or_field(true)
        rule annotation_member() -> SyntaxNode = top_level() / annotation_element() / method_or_field(true)

        rule member_modifiers(in_interface: bool) -> Vec<SyntaxNode>
            = values:(annot:annotation() { Some(annot) }
                / (t("public") / t("protected")
                  / t("private") (check(!in_interface) / since(Java11, "Java 11 or later for private interface methods"))
                  / t("abstract") / t("static") / t("final") / t("native") / t("strictfp")
                  / t("synchronized") / t("transient") / t("volatile") / t("default")) { None }
              )* { values.into_iter().flatten().collect() }

        rule method_or_field(in_interface: bool) -> SyntaxNode
            = start:position!() modifiers:member_modifiers(in_interface)
              built:(method() / field()) end:position!()
              { SyntaxNode::new(built.kind, start..end, modifiers.into_iter().chain(built.children).collect()) }

        rule method() -> SyntaxNode = n(Method, <
            generics:type_parameters()? result:(java_type() / n(Type, <t("void") { vec![] }>)) id()
            params:parameters() dimensions:dimension()* thrown:throws()?
            body:(value:block() { Some(value) } / t(";") { None })
            { generics.into_iter().flatten().chain([result]).chain(params).chain(dimensions.into_iter().flatten())
                .chain(thrown.into_iter().flatten()).chain(body).collect() }
        >)
        rule field() -> SyntaxNode = n(Field, <
            ty:java_type() decls:(variable(false) ++ t(",")) t(";")
            { [ty].into_iter().chain(decls).collect() }
        >)
        rule annotation_element() -> SyntaxNode = n(Method, <
            modifiers:member_modifiers(true) ty:java_type() id() t("(") t(")") dims:dimension()*
            value:(t("default") item:element_value() { item })? t(";")
            { modifiers.into_iter().chain([ty]).chain(dims.into_iter().flatten()).chain(value).collect() }
        >)
        rule constructor_modifiers() -> Vec<SyntaxNode>
            = values:(a:annotation() { Some(a) } / (t("public") / t("protected") / t("private")) { None })*
              { values.into_iter().flatten().collect() }
        rule constructor() -> SyntaxNode = n(Constructor, <
            modifiers:constructor_modifiers() generics:type_parameters()? type_id()
            params:parameters() thrown:throws()? body:constructor_body()
            { list([modifiers, generics.unwrap_or_default(), params, thrown.unwrap_or_default(), vec![body]]) }
        >)
        rule compact_constructor() -> SyntaxNode = n(CompactConstructor, <
            modifiers:constructor_modifiers() type_id() body:constructor_body()
            { modifiers.into_iter().chain([body]).collect() }
        >)
        rule constructor_body() -> SyntaxNode = n(Block, <
            t("{") before:(check(options.version >= Java25) values:block_item()* { values })?
            invoke:constructor_invocation()? after:block_item()* t("}")
            { before.into_iter().flatten().chain(invoke).chain(after).collect() }
        >)
        rule constructor_invocation() -> SyntaxNode = n(ConstructorInvocation, <
            qualifier:(value:postfix_base() t(".") &(type_arguments()? t("super") t("(")) { value })?
            types:type_arguments()? (t("this") / t("super")) args:arguments() t(";")
            { qualifier.into_iter().chain(types.into_iter().flatten()).chain(args).collect() }
        >)
        rule initializer() -> SyntaxNode = n(Initializer, <
            t("static")? body:block() { vec![body] }
        >)
        rule throws() -> Vec<SyntaxNode>
            = t("throws") values:(class_type() ++ t(",")) { values }

        rule parameters() -> Vec<SyntaxNode>
            = t("(") values:(
                receiver:receiver_parameter() rest:(t(",") values:(formal_parameter(false) ++ t(",")) { values })?
                &t(")") { [receiver].into_iter().chain(rest.into_iter().flatten()).collect() }
                / (formal_parameter(false) ** t(","))
              ) t(")") { values }
        rule receiver_parameter() -> SyntaxNode = n(Parameter, <
            value:java_type() (id() t("."))? t("this") { vec![value] }
        >)
        rule formal_parameter(allow_unnamed: bool) -> SyntaxNode = n(Parameter, <
            annotations:variable_modifiers() ty:java_type()
            trailing:(a:annotation()* t("...") parameter_name(allow_unnamed) &t(")") { a }
                / declarator_id(allow_unnamed))
            { annotations.into_iter().chain([ty]).chain(trailing).collect() }
        >)
        rule parameter_name(allow_unnamed: bool)
            = (check(allow_unnamed) unnamed()) / id()
        rule declarator_id(allow_unnamed: bool) -> Vec<SyntaxNode>
            = (check(allow_unnamed) unnamed() { vec![] })
            / id() dimensions:dimension()* { dimensions.into_iter().flatten().collect() }

        rule java_type() -> SyntaxNode = n(Type, <
            base:(primitive() / class_type_parts()) dimensions:dimension()*
            { base.into_iter().chain(dimensions.into_iter().flatten()).collect() }
        >)
        rule reference_type() -> SyntaxNode = n(Type, <
            base:primitive() dims:dimension()+ { base.into_iter().chain(dims.into_iter().flatten()).collect() }
            / base:class_type_parts() dims:dimension()* { base.into_iter().chain(dims.into_iter().flatten()).collect() }
        >)
        rule primitive() -> Vec<SyntaxNode> = annotations:annotation()* primitive_word() { annotations }
        rule primitive_word()
            = t("byte") / t("short") / t("int") / t("long") / t("char") / t("float") / t("double") / t("boolean")
        rule dimension() -> Vec<SyntaxNode>
            = annotations:annotation()* t("[") t("]") { annotations }
        rule class_type() -> SyntaxNode = n(Type, <class_type_parts()>)
        rule class_type_parts() -> Vec<SyntaxNode>
            = head:class_segment() tail:(t(".") segment:class_segment() { segment })*
              { head.into_iter().chain(tail.into_iter().flatten()).collect() }
        rule class_segment() -> Vec<SyntaxNode>
            = annotations:annotation()* type_id() arguments:type_arguments()?
              { annotations.into_iter().chain(arguments.into_iter().flatten()).collect() }
            / id() &(t(".") (id() / t("@"))) { vec![] }
        rule type_arguments() -> Vec<SyntaxNode>
            = t("<") values:(type_argument() ++ t(",")) t(">") { values }
        rule type_argument() -> SyntaxNode
            = reference_type() / n(Type, <
                annotations:annotation()* t("?") bound:((t("extends") / t("super")) value:reference_type() { value })?
                { annotations.into_iter().chain(bound).collect() }
            >)
        rule type_parameters() -> Vec<SyntaxNode>
            = t("<") values:(type_parameter() ++ t(",")) t(">") { values }
        rule type_parameter() -> SyntaxNode = n(TypeParameter, <
            annotations:annotation()* type_id() bounds:(t("extends") values:(class_type() ++ t("&")) { values })?
            { annotations.into_iter().chain(bounds.into_iter().flatten()).collect() }
        >)

        rule annotation() -> SyntaxNode = n(Annotation, <
            t("@") type_name()
            values:(t("(") vals:(values:(element_pair() ++ t(",")) { values }
                / value:element_value() { vec![value] })? t(")") { vals.unwrap_or_default() })?
            { values.unwrap_or_default() }
        >)
        rule element_pair() -> SyntaxNode = id() t("=") value:element_value() { value }
        rule element_value() -> SyntaxNode
            = annotation() / element_array() / conditional(true)
        rule element_array() -> SyntaxNode = n(ArrayInitializer, <
            t("{") values:(element_value() ** t(",")) t(",")? t("}") { values }
        >)
        rule array_initializer() -> SyntaxNode = n(ArrayInitializer, <
            t("{") values:(variable_initializer() ** t(",")) t(",")? t("}") { values }
        >)
        rule variable_initializer() -> SyntaxNode = array_initializer() / expression()
        rule variable_modifiers() -> Vec<SyntaxNode>
            = values:(a:annotation() { Some(a) } / t("final") { None })* { values.into_iter().flatten().collect() }
        rule variable(allow_unnamed: bool) -> SyntaxNode = n(Variable, <
            dimensions:declarator_id(allow_unnamed) value:(t("=") init:variable_initializer() { init })?
            { dimensions.into_iter().chain(value).collect() }
        >)
        rule inferred_type() -> SyntaxNode = n(InferredType, <
            t("var") !t(".") since(Java11, "Java 11 or later for local variable type inference") { vec![] }
        >)
        rule local_decl() -> SyntaxNode = n(LocalDeclaration, <
            mods:variable_modifiers() ty:(inferred_type() / java_type()) vars:(variable(true) ++ t(","))
            { mods.into_iter().chain([ty]).chain(vars).collect() }
        >)

        // Blocks and statements
        rule block() -> SyntaxNode = n(Block, <
            t("{") values:block_item()* t("}") { values }
        >)
        rule block_item() -> SyntaxNode
            = local_type() / value:local_decl() t(";") { value } / statement()
        rule local_type() -> SyntaxNode
            = value:type_declaration() {?
                match value.kind {
                    Class => Ok(value),
                    Interface | Enum | Record if options.version >= Java17 => Ok(value),
                    Interface | Enum | Record => Err("Java 17 or later for local enum, interface, and record declarations"),
                    _ => Err("local class or normal interface declaration"),
                }
              }
        rule statement() -> SyntaxNode
            = block()
            / n(Empty, <t(";") { vec![] }>)
            / n(If, <
                t("if") condition:condition() yes:statement() no:(t("else") child:statement() { child })?
                { [condition, yes].into_iter().chain(no).collect() }
              >)
            / n(While, <t("while") condition:condition() body:statement() { vec![condition, body] }>)
            / n(Do, <t("do") body:statement() t("while") condition:condition() t(";") { vec![body, condition] }>)
            / for_statement()
            / n(SwitchStatement, <
                t("switch") value:condition() arms:switch_body() { [value].into_iter().chain(arms).collect() }
              >)
            / n(Break, <t("break") id()? t(";") { vec![] }>)
            / n(Continue, <t("continue") id()? t(";") { vec![] }>)
            / n(Return, <t("return") value:expression()? t(";") { value.into_iter().collect() }>)
            / throw_statement()
            / n(Yield, <t("yield") since(Java17, "Java 17 or later for yield statements") value:expression() t(";") { vec![value] }>)
            / n(Assert, <
                t("assert") test:expression() detail:(t(":") detail:expression() { detail })? t(";")
                { [test].into_iter().chain(detail).collect() }
              >)
            / n(Synchronized, <t("synchronized") monitor:condition() body:block() { vec![monitor, body] }>)
            / try_statement()
            / n(Label, <id() t(":") value:statement() { vec![value] }>)
            / n(ExpressionStatement, <value:statement_expression() t(";") { vec![value] }>)

        rule condition() -> SyntaxNode = t("(") value:expression() t(")") { value }
        rule throw_statement() -> SyntaxNode = n(Throw, <t("throw") value:expression() t(";") { vec![value] }>)
        rule for_statement() -> SyntaxNode
            = n(EnhancedFor, <
                t("for") t("(") decl:local_decl() t(":") iterable:expression() t(")") body:statement()
                { vec![decl, iterable, body] }
              >)
            / n(For, <
                t("for") t("(") init:(value:local_decl() { vec![value] } / (statement_expression() ** t(","))) t(";")
                test:expression()? t(";") update:(statement_expression() ** t(",")) t(")") body:statement()
                { init.into_iter().chain(test).chain(update).chain([body]).collect() }
              >)

        rule try_statement() -> SyntaxNode = n(Try, <
            t("try") resources:resource_specification()? body:block() handlers:catch_clause()* cleanup:finally_clause()?
            {? if resources.is_none() && handlers.is_empty() && cleanup.is_none() {
                Err("catch or finally after try")
            } else {
                Ok(resources.into_iter().flatten().chain([body]).chain(handlers).chain(cleanup).collect())
            } }
        >)
        rule catch_clause() -> SyntaxNode = n(Catch, <
            t("catch") t("(") param:n(Parameter, <
                mods:variable_modifiers() types:(class_type() ++ t("|")) dims:declarator_id(true)
                { list([mods, types, dims]) }
            >) t(")") body:block() { vec![param, body] }
        >)
        rule finally_clause() -> SyntaxNode = n(Finally, <t("finally") body:block() { vec![body] }>)
        rule resource_specification() -> Vec<SyntaxNode>
            = t("(") resources:(resource() ++ t(";")) t(";")? t(")") { resources }
        rule resource() -> SyntaxNode
            = local_decl()
            / since(Java11, "Java 11 or later for references to try-with-resources variables")
              value:postfix_base() {?
                if matches!(value.kind, Name | MemberAccess) { Ok(value) } else { Err("resource variable") }
              }

        rule switch_body() -> Vec<SyntaxNode>
            = t("{") arms:(switch_rule()+ / switch_group()*) t("}") { arms }
        rule switch_rule() -> SyntaxNode = n(SwitchArm, <
            label:case_label() t("->") since(Java17, "Java 17 or later for arrow switch rules")
            body:(block() / throw_statement() / value:expression() t(";") { value })
            { vec![label, body] }
        >)
        rule switch_group() -> SyntaxNode = n(SwitchArm, <
            labels:(value:case_label() t(":") { value })+ statements:block_item()*
            { labels.into_iter().chain(statements).collect() }
        >)
        rule case_label() -> SyntaxNode = n(CaseLabel, <
            t("default") { vec![] }
            / t("case") children:(
                null:n(Literal, <t("null") since(Java21, "Java 21 or later for case null") { vec![] }>)
                (t(",") t("default"))? { vec![null] }
                / since(Java21, "Java 21 or later for switch patterns")
                  patterns:(case_pattern() ++ t(","))
                  guard:(t("when") value:expression_before_arm() { value })?
                  { patterns.into_iter().chain(guard).collect() }
                / !(t("null") check(options.version < Java21))
                  values:(conditional(false) ++ t(","))
                  {? if values.len() <= 1 || options.version >= Java17 {
                      Ok(values)
                  } else { Err("Java 17 or later for multiple switch constants") } }
              ) { children }
        >)
        rule case_pattern() -> SyntaxNode = type_pattern(false) / record_pattern()
        rule record_pattern() -> SyntaxNode = n(RecordPattern, <
            since(Java21, "Java 21 or later for record patterns") ty:reference_type()
            t("(") components:(component_pattern() ** t(",")) t(")")
            { [ty].into_iter().chain(components).collect() }
        >)
        rule component_pattern() -> SyntaxNode
            = unnamed_pattern() / record_pattern() / type_pattern(true)
        rule unnamed_pattern() -> SyntaxNode = n(UnnamedPattern, <unnamed() { vec![] }>)
        rule type_pattern(component: bool) -> SyntaxNode = n(TypePattern, <
            mods:variable_modifiers() ty:(
                reference_type()
                / (check(component) / preview()) value:n(Type, <primitive()>) { value }
                / check(component) value:inferred_type() { value }
            ) dims:declarator_id(true)
            { mods.into_iter().chain([ty]).chain(dims).collect() }
        >)

        // Expressions, ordered from lowest to highest precedence.
        rule expression() -> SyntaxNode = lambda() / assignment(true)
        // At the end of a switch guard, an arrow after an identifier belongs to
        // the arm. Parenthesized subexpressions still use the normal rules.
        rule expression_before_arm() -> SyntaxNode = assignment(false)
        rule assignment(allow_lambda: bool) -> SyntaxNode
            = left:conditional(allow_lambda) tail:(
                assignment_operator() right:(
                    check(allow_lambda) value:lambda() { value }
                    / assignment(allow_lambda)
                ) { right }
              )?
              {?
                  if let Some(right) = tail {
                      if !assignment_target(&left) {
                          return Err("an assignment target");
                      }
                      let end = right.tokens.end;
                      Ok(extend_node(left, Assignment, end, vec![right]))
                  } else {
                      Ok(left)
                  }
              }
        rule assignment_operator()
            = t("=") / t("*=") / t("/=") / t("%=") / t("+=") / t("-=")
            / t("<<=") / t("&=") / t("^=") / t("|=")
            / t(">") adjacent() t(">") (adjacent() t(">"))? adjacent() t("=")
        rule conditional(allow_lambda: bool) -> SyntaxNode
            = test:logic(allow_lambda) tail:(
                t("?") yes:expression() t(":")
                no:(check(allow_lambda) value:lambda() { value } / conditional(allow_lambda))
                { (yes, no) }
              )?
              { if let Some((yes, no)) = tail {
                  let end = no.tokens.end;
                  extend_node(test, Conditional, end, vec![yes, no])
              } else { test } }
        rule logic(allow_lambda: bool) -> SyntaxNode = precedence!{
            a:@ t("||") b:(@) { binary(a, b) }
            --
            a:@ t("&&") b:(@) { binary(a, b) }
            --
            a:@ t("|") b:(@) { binary(a, b) }
            --
            a:@ t("^") b:(@) { binary(a, b) }
            --
            a:@ t("&") b:(@) { binary(a, b) }
            --
            a:@ (t("==") / t("!=")) b:(@) { binary(a, b) }
            --
            value:relational(allow_lambda) { value }
        }
        rule relational(allow_lambda: bool) -> SyntaxNode
            = left:arithmetic(allow_lambda) rest:(
                (t("<") / t("<=") / t(">") adjacent() t("=") / t(">"))
                    right:arithmetic(allow_lambda) { (Binary, right) }
                / t("instanceof") right:instanceof_operand() { (Instanceof, right) }
            )* {
                rest.into_iter().fold(left, |left, (kind, right)| {
                    let end = right.tokens.end;
                    extend_node(left, kind, end, vec![right])
                })
            }
        rule instanceof_operand() -> SyntaxNode
            = (since(Java17, "Java 17 or later for instanceof type patterns") pattern:type_pattern(false) { pattern })
            / record_pattern() / reference_type() / preview() value:n(Type, <primitive()>) { value }
        rule arithmetic(allow_lambda: bool) -> SyntaxNode = precedence!{
            a:@ (t("<<") / t(">") adjacent() t(">") (adjacent() t(">"))?) b:(@) { binary(a, b) }
            --
            a:@ (t("+") / t("-")) b:(@) { binary(a, b) }
            --
            a:@ (t("*") / t("/") / t("%")) b:(@) { binary(a, b) }
            --
            value:unary(allow_lambda) { value }
        }
        rule unary(allow_lambda: bool) -> SyntaxNode
            = n(Increment, <(t("++") / t("--")) child:unary(allow_lambda) { vec![child] }>)
            / n(Unary, <(t("+") / t("-")) child:unary(allow_lambda) { vec![child] }>)
            / unary_not_plus_minus(allow_lambda)
        rule unary_not_plus_minus(allow_lambda: bool) -> SyntaxNode
            = n(Unary, <(t("!") / t("~")) child:unary(allow_lambda) { vec![child] }>)
            / cast(allow_lambda)
            / base:postfix_base() update:((t("++") / t("--")) at:position!() { at })?
              { if let Some(end) = update { extend_node(base, Increment, end, vec![]) } else { base } }
        rule cast(allow_lambda: bool) -> SyntaxNode = n(Cast, <
            t("(") ty:n(Type, <primitive()>) t(")") value:unary(allow_lambda) { vec![ty, value] }
            / t("(") ty:reference_type() bounds:(t("&") bound:class_type() { bound })*
              t(")") value:(
                  check(allow_lambda) value:lambda() { value }
                  / unary_not_plus_minus(allow_lambda)
              )
              { [ty].into_iter().chain(bounds).chain([value]).collect() }
        >)
        rule statement_expression() -> SyntaxNode
            = value:expression() {?
                if matches!(value.kind, Assignment | Increment | Call | NewObject) {
                    Ok(value)
                } else {
                    Err("assignment, increment, method invocation, or class instance creation")
                }
              }

        rule postfix_base() -> SyntaxNode
            = head:primary() tail:postfix_suffix()*
              { tail.into_iter().fold(head, |left, (kind, end, children)| extend_node(left, kind, end, children)) }
        rule postfix_suffix() -> (SyntaxKind, usize, Vec<SyntaxNode>)
            = t("[") value:expression() t("]") end:position!() { (ArrayAccess, end, vec![value]) }
            / t(".") value:new_object() { (NewObject, value.tokens.end, value.children) }
            / t(".") t("this") end:position!() { (This, end, vec![]) }
            / t(".") t("super") &(t(".") / t("::")) end:position!() { (Super, end, vec![]) }
            / t(".") types:type_arguments()? id() args:arguments() end:position!()
              { (Call, end, types.into_iter().flatten().chain(args).collect()) }
            / t(".") id() end:position!() { (MemberAccess, end, vec![]) }
            / t("::") types:type_arguments()? id() end:position!()
              { (MethodReference, end, types.unwrap_or_default()) }
        rule primary() -> SyntaxNode
            = literal()
            / n(Parenthesized, <value:condition() { vec![value] }>)
            / n(This, <t("this") { vec![] }>)
            / n(Super, <t("super") &(t(".") / t("::")) { vec![] }>)
            / n(SwitchExpression, <
                t("switch") since(Java17, "Java 17 or later for switch expressions")
                value:condition() arms:switch_body()
                { [value].into_iter().chain(arms).collect() }
              >)
            / new_array() / new_object() / class_literal() / type_method_reference()
            / n(Call, <unqualified_method_name() args:arguments() { args }>)
            / n(Name, <id() { vec![] }>)
        rule unqualified_method_name()
            = !(t("yield") check(options.version >= Java17)) id()
        rule literal() -> SyntaxNode = n(Literal, <
            ([token if matches!(token.kind, TokenKind::Integer | TokenKind::FloatingPoint
                | TokenKind::Character | TokenKind::String | TokenKind::TextBlock)]
              / t("true") / t("false") / t("null")) { vec![] }
        >)
        rule class_literal() -> SyntaxNode = n(ClassLiteral, <
            ty:n(Type, <
                t("void") { vec![] }
                / (primitive_word() / type_name()) (t("[") t("]"))* { vec![] }
            >) t(".") t("class") { vec![ty] }
        >)
        rule type_method_reference() -> SyntaxNode = n(MethodReference, <
            ty:reference_type() t("::") types:type_arguments()? (t("new") / id())
            { [ty].into_iter().chain(types.into_iter().flatten()).collect() }
        >)
        rule new_object() -> SyntaxNode = n(NewObject, <
            t("new") types:type_arguments()? ty:class_type() diamond:(t("<") t(">"))? args:arguments()
            body:( (check(diamond.is_none()) / since(Java11, "Java 11 or later for diamond in anonymous classes"))
                members:class_body() { members })?
            { types.into_iter().flatten().chain([ty]).chain(args).chain(body.into_iter().flatten()).collect() }
        >)
        rule new_array() -> SyntaxNode = n(NewArray, <
            t("new") ty:n(Type, <primitive() / class_type_parts()>)
            values:(dims:dimension_expression()+ empty:dimension()*
                { dims.into_iter().chain(empty.into_iter().flatten()).collect::<Vec<_>>() }
                / empty:dimension()+ value:array_initializer()
                { empty.into_iter().flatten().chain([value]).collect() })
            { [ty].into_iter().chain(values).collect() }
        >)
        rule dimension_expression() -> SyntaxNode = n(ArrayAccess, <
            annot:annotation()* t("[") length:expression() t("]")
            { annot.into_iter().chain([length]).collect() }
        >)
        rule arguments() -> Vec<SyntaxNode> = t("(") values:(expression() ** t(",")) t(")") { values }

        rule lambda() -> SyntaxNode = n(Lambda, <
            params:lambda_parameters() t("->") body:(block() / expression())
            { params.into_iter().chain([body]).collect() }
        >)
        rule lambda_parameters() -> Vec<SyntaxNode>
            = value:concise_lambda_parameter() { vec![value] }
            / t("(") params:(
                values:(inferred_lambda_parameter() ++ t(",")) &t(")") { values }
                / values:(formal_parameter(true) ++ t(",")) &t(")") { values }
                / (concise_lambda_parameter() ** t(","))
              ) t(")") { params }
        rule concise_lambda_parameter() -> SyntaxNode = n(Parameter, <
            (unnamed() / !t("_") id()) { vec![] }
        >)
        rule inferred_lambda_parameter() -> SyntaxNode = n(Parameter, <
            annotations:variable_modifiers() ty:inferred_type() parameter_name(true)
            { annotations.into_iter().chain([ty]).collect() }
        >)
    }
}
