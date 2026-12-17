import jakarta.el.*;
import java.util.*;

public class ElLambdaProbe {
    static class Context extends ELContext {
        public ELResolver getELResolver() { return null; }
        public FunctionMapper getFunctionMapper() { return null; }
        public VariableMapper getVariableMapper() { return null; }
    }

    static class Body extends ValueExpression {
        final String name;
        Body(String name) { this.name = name; }
        @SuppressWarnings("unchecked")
        public <T> T getValue(ELContext ctx) {
            if ("outer".equals(name)) return (T) new LambdaExpression(List.of("y"), new Body("inner"));
            if ("throw".equals(name)) throw new IllegalStateException("failure");
            return (T) (ctx.getLambdaArgument("x") + "/" + ctx.getLambdaArgument("y"));
        }
        public void setValue(ELContext c, Object value) { throw new UnsupportedOperationException(); }
        public boolean isReadOnly(ELContext c) { return true; }
        public Class<?> getType(ELContext c) { return Object.class; }
        public Class<?> getExpectedType() { return Object.class; }
        public String getExpressionString() { return name; }
        public boolean isLiteralText() { return false; }
        public int hashCode() { return name.hashCode(); }
        public boolean equals(Object value) { return value == this; }
    }

    public static void main(String[] args) {
        Context context = new Context();
        context.enterLambdaScope(Map.of("x", "original"));
        LambdaExpression outer = new LambdaExpression(List.of("x"), new Body("outer"));
        outer.setELContext(context);
        LambdaExpression one = (LambdaExpression) outer.invoke(1);
        LambdaExpression two = (LambdaExpression) outer.invoke(context, 2);
        System.out.println(one.invoke(context, "a"));
        System.out.println(two.invoke(context, "b"));
        System.out.println(one.invoke(context, "c", "unused"));
        try { outer.invoke(); }
        catch (ELException expected) { System.out.println("missing"); }
        LambdaExpression failing = new LambdaExpression(List.of("x"), new Body("throw"));
        try { failing.invoke(context, "temp"); }
        catch (IllegalStateException expected) { System.out.println(expected.getMessage()); }
        System.out.println(context.getLambdaArgument("x") + ":" + context.isLambdaArgument("y"));
        context.exitLambdaScope();
        System.out.println(context.isLambdaArgument("x"));
    }
}
