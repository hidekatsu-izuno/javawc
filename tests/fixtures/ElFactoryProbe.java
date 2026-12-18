import jakarta.el.*;
import java.util.Properties;

public class ElFactoryProbe {
    static class Context extends ELContext {
        final CompositeELResolver resolver = new CompositeELResolver();
        public ELResolver getELResolver() { return resolver; }
        public FunctionMapper getFunctionMapper() { return null; }
        public VariableMapper getVariableMapper() { return null; }
    }

    public static void main(String[] args) {
        Context c = new Context();
        c.addEvaluationListener(new EvaluationListener() {
            public void beforeEvaluation(ELContext context, String text) { System.out.println("before " + text); }
            public void afterEvaluation(ELContext context, String text) { System.out.println("after " + text); }
        });
        ExpressionFactory f = ExpressionFactory.newInstance();
        System.out.println(f != ExpressionFactory.newInstance(new Properties()));
        System.out.println(f.coerceToType("23", Integer.class) + 4);
        ValueExpression literal = f.createValueExpression("23", Integer.class);
        System.out.println(literal.getExpressionString() + " " + literal.isLiteralText());
        System.out.println(literal.getExpectedType() == Integer.class);
        System.out.println(literal.getType(c) == String.class);
        System.out.println(literal.getValue(c).getClass() == Integer.class);
        System.out.println(literal.equals(f.createValueExpression("23", String.class)));
        System.out.println(literal.hashCode() == "23".hashCode());
        System.out.println(literal.isReadOnly(c));
        try { literal.setValue(c, 5); } catch (PropertyNotWritableException e) { System.out.println("readonly"); }
        ValueExpression empty = f.createValueExpression(null, Object.class);
        System.out.println(empty.getType(c) == null && empty.getValue(c) == null);
        try { f.createValueExpression("bad", null); } catch (NullPointerException e) { System.out.println("type"); }
    }
}
