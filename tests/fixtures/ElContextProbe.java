import jakarta.el.*;
import java.util.*;

public class ElContextProbe {
    static class Context extends ELContext {
        public ELResolver getELResolver() { return null; }
        public FunctionMapper getFunctionMapper() { return null; }
        public VariableMapper getVariableMapper() { return null; }
    }

    static class Listener extends EvaluationListener {
        public void beforeEvaluation(ELContext c, String text) { System.out.println("before:" + text); }
        public void afterEvaluation(ELContext c, String text) { System.out.println("after:" + text); }
        public void propertyResolved(ELContext c, Object base, Object property) {
            System.out.println("resolved:" + c.isPropertyResolved() + ":" + base + ":" + property);
        }
    }

    static class ExpressionProbe extends MethodExpression {
        private int calls;
        public String getExpressionString() { return "test" + ++calls; }
        public boolean isLiteralText() { return false; }
        public int hashCode() { return 1; }
        public boolean equals(Object value) { return value == this; }
        public MethodInfo getMethodInfo(ELContext c) { return null; }
        public Object invoke(ELContext c, Object[] args) { return null; }
    }

    static void bindings(ELContext c) {
        System.out.println(c.isLambdaArgument("x") + ":" + c.getLambdaArgument("x")
                + ":" + c.getLambdaArgument("y") + ":" + c.isLambdaArgument("z"));
    }

    public static void main(String[] args) {
        ELContext c = new Context();
        System.out.println(c.getLocale() + ":" + (c.getEvaluationListeners() == null)
                + ":" + c.isPropertyResolved() + ":" + c.getContext(String.class));
        c.notifyBeforeEvaluation("empty");
        c.exitLambdaScope();
        c.setLocale(Locale.JAPAN);
        c.putContext(String.class, "first");
        c.putContext(String.class, "last");
        System.out.println(c.getLocale() + ":" + c.getContext(String.class));
        try { c.putContext(String.class, null); }
        catch (NullPointerException expected) { System.out.println("null value"); }
        try { c.getContext(null); }
        catch (NullPointerException expected) { System.out.println("null class"); }
        c.addEvaluationListener(new EvaluationListener() {
            public void beforeEvaluation(ELContext c, String value) { throw new IllegalArgumentException("before"); }
            public void afterEvaluation(ELContext c, String value) { throw new IllegalArgumentException("after"); }
            public void propertyResolved(ELContext c, Object base, Object key) { throw new IllegalArgumentException("property"); }
        });
        c.addEvaluationListener(new Listener());
        try { c.notifyBeforeEvaluation("test"); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { c.notifyAfterEvaluation("test"); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { c.setPropertyResolved("bean", "name"); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage() + ":" + c.isPropertyResolved()); }
        c.getEvaluationListeners().remove(0);
        c.setPropertyResolved("bean", "name");
        c.setPropertyResolved(false);
        c.notifyPropertyResolved("bean", "next");
        ExpressionProbe method = new ExpressionProbe();
        System.out.println(method.isParametersProvided() + ":" + method.getMethodReference(c));
        bindings(c);
        c.enterLambdaScope(Map.of("x", 3, "y", 4));
        bindings(c);
        Map<String, Object> nested = new HashMap<>();
        nested.put("x", null);
        c.enterLambdaScope(nested);
        bindings(c);
        c.exitLambdaScope();
        bindings(c);
        c.exitLambdaScope();
        try { c.exitLambdaScope(); }
        catch (EmptyStackException expected) { System.out.println("empty"); }
    }
}
