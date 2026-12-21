import jakarta.el.*;
import java.lang.reflect.Method;
import java.math.BigDecimal;
import java.math.BigInteger;
import java.util.*;

public class ElProcessorProbe {
    public static class Counter {
        private int count;
        public Counter(int count) { this.count = count; }
        public int getCount() { return count; }
        public void setCount(int count) { this.count = count; }
        public int add(int a, int b) { return a + b; }
        public Long sum(Long a, Long b) { return a + b; }
        public String greet(String name) { return "hi " + name; }
        public String getNothing() { return null; }
    }

    public static int twice(int x) { return x * 2; }
    public static int triple(int x) { return x * 3; }
    public static int add(int a, int b) { return a + b; }
    public static String greet(String name) { return "hello " + name; }
    public static String join(String sep, String... parts) {
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < parts.length; i++) {
            if (i > 0) sb.append(sep);
            sb.append(parts[i]);
        }
        return sb.toString();
    }
    public int instanceOnly() { return 1; }

    public static void main(String[] args) throws Exception {
        ELProcessor el = new ELProcessor();
        ELManager mgr = el.getELManager();
        System.out.println("mgr " + (mgr != null) + " " + (mgr == el.getELManager())
                + " " + (new ELProcessor().getELManager() != mgr));

        // Arithmetic, precedence, unary, BigDecimal/BigInteger
        System.out.println("arith " + el.eval("1 + 2 * 3") + " " + el.eval("(1 + 2) * 3")
                + " " + el.eval("10 - 3") + " " + el.eval("10 / 4")
                + " " + el.eval("10 div 4") + " " + el.eval("10 % 3")
                + " " + el.eval("10 mod 3") + " " + el.eval("-5") + " " + el.eval("--5"));
        el.defineBean("bd1", new BigDecimal("1.5"));
        el.defineBean("bd2", new BigDecimal("2.25"));
        el.defineBean("bi1", new BigInteger("100000000000000000000"));
        System.out.println("big " + el.eval("bd1 + bd2") + " " + el.eval("bi1 + 5"));

        // Comparisons, logical, short-circuit, ternary, empty, concat
        System.out.println("cmp " + el.eval("3 == 3") + " " + el.eval("3 eq 4")
                + " " + el.eval("3 != 4") + " " + el.eval("3 ne 3")
                + " " + el.eval("2 < 3") + " " + el.eval("2 lt 2")
                + " " + el.eval("3 > 2") + " " + el.eval("3 gt 3")
                + " " + el.eval("2 <= 2") + " " + el.eval("3 le 2")
                + " " + el.eval("3 >= 3") + " " + el.eval("2 ge 3"));
        System.out.println("logic " + el.eval("true && false") + " " + el.eval("true and true")
                + " " + el.eval("false || true") + " " + el.eval("false or false")
                + " " + el.eval("!false") + " " + el.eval("not true")
                + " " + el.eval("false && (1 % 0 == 0)") + " " + el.eval("true || (1 % 0 == 0)"));
        System.out.println("ternary " + el.eval("2 < 3 ? 'yes' : 'no'") + " " + el.eval("2 > 3 ? 'yes' : 'no'"));
        el.defineBean("emptyList", Collections.emptyList());
        el.defineBean("items", Arrays.asList("a", "b", "c"));
        el.defineBean("emptyMap", Collections.emptyMap());
        el.defineBean("emptyArr", new int[0]);
        el.defineBean("emptyObjects", new String[0]);
        el.defineBean("arr", new int[]{9, 8});
        System.out.println("empty " + el.eval("empty null") + " " + el.eval("empty ''")
                + " " + el.eval("empty 'x'") + " " + el.eval("empty emptyList")
                + " " + el.eval("empty items") + " " + el.eval("empty emptyMap")
                + " " + el.eval("empty emptyArr") + " " + el.eval("empty arr") + " " + el.eval("empty emptyObjects"));
        System.out.println("concat " + el.eval("'foo' += '-' += 42") + " " + el.eval("'a\\'b'"));

        // Semicolon, assignment, collections, lambdas
        System.out.println("semi " + el.eval("x = 5; x * 2") + " " + el.eval("x"));
        List<?> litList = (List<?>) el.eval("[10, 20, 30]");
        Set<?> litSet = (Set<?>) el.eval("{'p', 'q'}");
        Map<?, ?> litMap = (Map<?, ?>) el.eval("{'k1': 1, 'k2': 2}");
        System.out.println("colls " + litList + " " + litSet.size() + " " + litSet.contains("p")
                + " " + litMap.size() + " " + litMap.get("k2"));
        System.out.println("lambda " + el.eval("(x -> x + 1)(41)")
                + " " + el.eval("((x, y) -> x * y)(6, 7)")
                + " " + el.eval("(() -> 99)()")
                + " " + el.eval("(x -> y -> x + y)(10)(32)")
                + " " + el.eval("f = n -> n * 3; f(4)"));

        // Beans, properties, setValue with coercion, variables, imports
        Counter counter = new Counter(10);
        el.defineBean("counter", counter);
        System.out.println("bean " + el.eval("counter.count") + " " + el.eval("counter['count']")
                + " " + el.eval("counter.add(4, 5)") + " " + el.eval("counter.greet('EL')"));
        el.setValue("counter.count", "42");
        el.setValue("fresh", "created");
        System.out.println("set " + counter.getCount() + " " + el.eval("fresh")
                + " " + el.getValue("123", Integer.class) + " " + el.getValue("true", Boolean.class));
        el.setValue("a", 7);
        el.setVariable("doubled", "a * 2");
        System.out.println("var1 " + el.eval("doubled"));
        el.setValue("a", 15);
        System.out.println("var2 " + el.eval("doubled"));
        el.setVariable("doubled", null);
        try {
            System.out.println("var3 " + el.eval("doubled"));
        } catch (PropertyNotFoundException e) {
            System.out.println("var3 PropertyNotFoundException");
        }
        mgr.importStatic("java.lang.Math.max");
        System.out.println("import " + el.eval("Math.max(3, 9)") + " " + el.eval("max(4, 11)")
                + " " + el.eval("Math.PI > 3"));

        // defineFunction (all overloads + errors)
        el.defineFunction("fn", "twice", "ElProcessorProbe", "twice");
        el.defineFunction("fn", "", "ElProcessorProbe", "triple");
        el.defineFunction("fn", "sum", "ElProcessorProbe", "int add(int, int)");
        el.defineFunction("fn", "join", "ElProcessorProbe", "String join(String, String...)");
        Method greetMethod = ElProcessorProbe.class.getMethod("greet", String.class);
        el.defineFunction("m", "hi", greetMethod);
        el.defineFunction("m", "greet", greetMethod);
        System.out.println("funcs " + el.eval("fn:twice(6)") + " " + el.eval("fn:triple(5)")
                + " " + el.eval("fn:sum(8, 9)") + " " + el.eval("fn:join('-', 'a', 'b', 'c')")
                + " " + el.eval("m:hi('world')") + " " + el.eval("m:greet('java')"));
        try {
            el.defineFunction("bad", "inst", ElProcessorProbe.class.getMethod("instanceOnly"));
        } catch (NoSuchMethodException e) { System.out.println("err-inst " + e.getClass().getName()); }
        try {
            el.defineFunction("bad", "miss", "NoSuchClass999", "foo");
        } catch (ClassNotFoundException e) { System.out.println("err-cls " + e.getClass().getName()); }
        try {
            el.defineFunction("bad", "miss", "ElProcessorProbe", "noSuchMethod");
        } catch (NoSuchMethodException e) { System.out.println("err-meth " + e.getClass().getName()); }
        try {
            el.defineFunction(null, "x", greetMethod);
        } catch (NullPointerException e) { System.out.println("err-npe " + e.getClass().getName()); }

        // ExpressionFactory.createValueExpression
        ExpressionFactory factory = ELManager.getExpressionFactory();
        StandardELContext ctx = new StandardELContext(factory);
        Map<String, Object> scope = new HashMap<>();
        scope.put("name", "Bob");
        scope.put("a", 3);
        scope.put("b", 4);
        ctx.addELResolver(new BeanNameELResolver(new BeanNameResolver() {
            public boolean isNameResolved(String k) { return scope.containsKey(k); }
            public Object getBean(String k) { return scope.get(k); }
            public boolean isReadOnly(String k) { return false; }
            public void setBeanValue(String k, Object v) { scope.put(k, v); }
        }));
        ctx.getELResolver().setValue(ctx, null, "counter", counter);

        ValueExpression comp = factory.createValueExpression(ctx, "Hello ${name}, sum=${a + b}!", String.class);
        System.out.println("ve-comp " + comp.getValue(ctx) + " " + comp.isLiteralText()
                + " " + comp.getExpressionString() + " " + (comp.getExpectedType() == String.class));
        ValueExpression lit = factory.createValueExpression(ctx, "plain", String.class);
        System.out.println("ve-lit " + lit.getValue(ctx) + " " + lit.isLiteralText()
                + " " + lit.isReadOnly(ctx) + " " + (lit.getType(ctx) == String.class));
        try { lit.setValue(ctx, "x"); }
        catch (PropertyNotWritableException e) { System.out.println("ve-lit-ro " + e.getClass().getName()); }
        ValueExpression esc = factory.createValueExpression(ctx, "\\${notExpr}", String.class);
        System.out.println("ve-esc " + esc.getValue(ctx) + " " + esc.isLiteralText());

        ValueExpression prop = factory.createValueExpression(ctx, "${counter.count}", Integer.class);
        System.out.println("ve-prop " + prop.isReadOnly(ctx) + " " + (prop.getType(ctx) == int.class));
        prop.setValue(ctx, 77);
        ValueReference vr = prop.getValueReference(ctx);
        System.out.println("ve-prop2 " + prop.getValue(ctx) + " " + (vr.getBase() == counter) + " " + vr.getProperty());

        ValueExpression eq1 = factory.createValueExpression(ctx, "${a + b}", Object.class);
        ValueExpression eq2 = factory.createValueExpression(ctx, "${a+b}", Integer.class);
        System.out.println("ve-eq " + eq1.equals(eq2) + " " + (eq1.hashCode() == eq2.hashCode()));

        // VariableMapper capture at creation time
        ctx.getVariableMapper().setVariable("v", factory.createValueExpression(10, Integer.class));
        ValueExpression captured = factory.createValueExpression(ctx, "${v + 1}", Integer.class);
        ctx.getVariableMapper().setVariable("v", factory.createValueExpression(99, Integer.class));
        System.out.println("ve-cap " + captured.getValue(ctx));

        // EvaluationListener notifications
        List<String> events = new ArrayList<>();
        ctx.addEvaluationListener(new EvaluationListener() {
            public void beforeEvaluation(ELContext c, String expr) { events.add("before:" + expr); }
            public void afterEvaluation(ELContext c, String expr) { events.add("after:" + expr); }
            public void propertyResolved(ELContext c, Object base, Object p) { events.add("res:" + p); }
        });
        prop.getValue(ctx);
        System.out.println("ve-events " + events);

        try { factory.createValueExpression(ctx, "${a}", null); }
        catch (NullPointerException e) { System.out.println("ve-npe-type " + e.getClass().getName()); }
        try { factory.createValueExpression(null, "${a}", Object.class); }
        catch (NullPointerException e) { System.out.println("ve-npe-ctx " + e.getClass().getName()); }
        try { factory.createValueExpression(ctx, "${1 + }", Object.class); }
        catch (ELException e) { System.out.println("ve-syntax " + e.getClass().getName()); }

        // ExpressionFactory.createMethodExpression
        StandardELContext mctx = new StandardELContext(factory);
        mctx.getELResolver().setValue(mctx, null, "counter", counter);

        MethodExpression litMe = factory.createMethodExpression(mctx, "outcome", String.class, new Class[0]);
        MethodInfo litInfo = litMe.getMethodInfo(mctx);
        System.out.println("me-lit " + litMe.isLiteralText() + " " + litMe.isParametersProvided()
                + " " + litMe.invoke(mctx, null) + " " + litInfo.getName()
                + " " + (litInfo.getReturnType() == String.class));
        MethodExpression litInt = factory.createMethodExpression(mctx, "42", Integer.class, new Class[0]);
        MethodExpression litVoid = factory.createMethodExpression(mctx, "ignored", void.class, new Class[0]);
        System.out.println("me-lit2 " + litInt.invoke(mctx, null));
        try {
            System.out.println("me-void " + litVoid.invoke(mctx, null));
        } catch (ELException expected) {
            System.out.println("me-void " + expected.getClass().getName());
        }

        MethodExpression dynMe = factory.createMethodExpression(
                mctx, "${counter.add}", int.class, new Class[]{int.class, int.class});
        MethodInfo dynInfo = dynMe.getMethodInfo(mctx);
        try {
            System.out.println("me-ref " + dynMe.getMethodReference(mctx).getMethodInfo().getName());
        } catch (MethodNotFoundException expected) {
            System.out.println("me-ref " + expected.getClass().getName());
        }
        System.out.println("me-dyn " + dynMe.isLiteralText() + " " + dynMe.isParametersProvided()
                + " " + dynMe.invoke(mctx, new Object[]{6, 7})
                + " " + dynInfo.getName() + " " + (dynInfo.getReturnType() == int.class)
                + " " + dynInfo.getParamTypes().length);

        // EL integer literals have type Long. Use an exact match for metadata
        // lookup and test coercion separately through invoke.
        MethodExpression coerced = factory.createMethodExpression(
                mctx, "${counter.add(10, 15)}", int.class, new Class[0]);
        System.out.println("me-coerced " + coerced.invoke(mctx, null));
        MethodExpression paramMe = factory.createMethodExpression(
                mctx, "${counter.sum(10, 15)}", Long.class, new Class[0]);
        MethodInfo paramInfo = paramMe.getMethodInfo(mctx);
        MethodReference paramRef = paramMe.getMethodReference(mctx);
        System.out.println("me-param " + paramMe.isParametersProvided()
                + " " + paramMe.invoke(mctx, null) + " " + paramInfo.getName()
                + " " + (paramRef.getBase() == counter) + " " + paramRef.getEvaluatedParameters().length);

        MethodExpression nullMe = factory.createMethodExpression(mctx, "${counter.getNothing}", String.class, new Class[0]);
        System.out.println("me-null " + nullMe.invoke(mctx, null));

        MethodExpression staticMe = factory.createMethodExpression(
                mctx, "${Math.max}", int.class, new Class[]{int.class, int.class});
        try {
            System.out.println("me-static " + staticMe.invoke(mctx, new Object[]{8, 19}));
        } catch (MethodNotFoundException expected) {
            System.out.println("me-static " + expected.getClass().getName());
        }

        MethodExpression dynMe2 = factory.createMethodExpression(
                mctx, "${counter.add}", int.class, new Class[]{int.class, int.class});
        System.out.println("me-eq " + dynMe.equals(dynMe2) + " " + (dynMe.hashCode() == dynMe2.hashCode()));

        try { factory.createMethodExpression(mctx, "${counter.add}", int.class, null); }
        catch (NullPointerException e) { System.out.println("me-npe-params " + e.getClass().getName()); }
        try { factory.createMethodExpression(null, "${counter.add}", int.class, new Class[0]); }
        catch (NullPointerException e) { System.out.println("me-npe-ctx " + e.getClass().getName()); }
        try { factory.createMethodExpression(mctx, "a${counter.add}", int.class, new Class[0]); }
        catch (ELException e) { System.out.println("me-comp-err " + e.getClass().getName()); }
    }
}
