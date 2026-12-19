import jakarta.el.*;
import jakarta.servlet.jsp.jstl.core.*;
import java.util.*;

public class JstlExpressionProbe {
    static final class Context extends ELContext {
        final CompositeELResolver resolver = new CompositeELResolver();
        public ELResolver getELResolver() { return resolver; }
        public FunctionMapper getFunctionMapper() { return null; }
        public VariableMapper getVariableMapper() { return null; }
    }

    static ValueExpression literal(Object value) {
        return ExpressionFactory.newInstance().createValueExpression(value, Object.class);
    }

    static void walk(Context ctx, Object source) {
        ValueExpression orig = literal(source);
        IteratedExpression expr = new IteratedExpression(orig, ",;");
        System.out.println(orig == expr.getValueExpression());
        for (int i : new int[]{0, 2, 3, 1}) {
            ValueExpression v = new IteratedValueExpression(expr, i);
            v.setValue(ctx, "ignored");
            System.out.println(i + "/" + v.getValue(ctx) + "/" + v.isReadOnly(ctx) + "/" + v.getType(ctx));
        }
    }

    public static void main(String[] args) {
        Context ctx = new Context();
        ctx.resolver.add(new ListELResolver());
        ctx.resolver.add(new ArrayELResolver());
        List<String> items = new ArrayList<>(List.of("a", "b", "c"));
        ValueExpression orig = literal(items);
        IndexedValueExpression index = new IndexedValueExpression(orig, 1);
        System.out.println(index.getValue(ctx) + "/" + index.getType(ctx) + "/" + index.isReadOnly(ctx));
        index.setValue(ctx, "B");
        System.out.println(items.get(1) + "/" + ctx.isPropertyResolved());
        String[] array = {"x"};
        new IndexedValueExpression(literal(array), 0).setValue(ctx, "X");
        System.out.println(array[0]);
        ValueExpression absent = new IndexedValueExpression(literal(null), 1);
        absent.setValue(ctx, "ignored");
        System.out.println(absent.getValue(ctx) + "/" + absent.getType(ctx) + "/" + absent.isReadOnly(ctx));
        for (ValueExpression expr : new ValueExpression[]{index, new IteratedValueExpression(new IteratedExpression(orig, null), 1)}) {
            System.out.println(expr.getExpressionString() + "/" + expr.isLiteralText() + "/" + expr.getExpectedType());
            System.out.println(expr.equals(orig) + "/" + (expr.hashCode() == orig.hashCode()));
        }
        walk(ctx, items);
        walk(ctx, items.iterator());
        walk(ctx, Collections.enumeration(items));
        walk(ctx, "a,b;;c");
        walk(ctx, Collections.singletonMap("name", "value"));
        walk(ctx, null);
        try {
            walk(ctx, 3);
        } catch (ELException ex) {
            System.out.println(ex.getMessage());
        }
    }
}
