import jakarta.el.*;
import java.util.Properties;

public class ElProviderProbe {
    public static final class Factory extends ExpressionFactory {
        static int created;
        final String source;

        public Factory() { source = "default"; created++; }
        public Factory(Properties props) { source = props.getProperty("source"); created++; }

        public <T> T coerceToType(Object input, Class<T> target) {
            if ("error".equals(input)) throw new ELException("provider");
            return target.cast(source + ":" + input);
        }
        public ValueExpression createValueExpression(Object value, Class<?> type) {
            throw new AssertionError();
        }
        public ValueExpression createValueExpression(ELContext ctx, String text, Class<?> type) {
            throw new AssertionError();
        }
        public MethodExpression createMethodExpression(ELContext ctx, String text,
                Class<?> type, Class<?>[] params) {
            throw new AssertionError();
        }
    }

    public static final class Context extends ELContext {
        final CompositeELResolver chain = new CompositeELResolver();
        public ELResolver getELResolver() { return chain; }
        public FunctionMapper getFunctionMapper() { return null; }
        public VariableMapper getVariableMapper() { return null; }
    }

    public static final class Converter extends TypeConverter {
        public <T> T convertToType(ELContext ctx, Object input, Class<T> target) {
            if ("handled".equals(input)) {
                ctx.setPropertyResolved(true);
                return null;
            }
            return null;
        }
    }

    public static void main(String[] args) {
        // The SPI must win over a conflicting system property.
        System.setProperty("jakarta.el.ExpressionFactory", "missing.Factory");
        Context ctx = new Context();
        ctx.chain.add(new Converter());
        ctx.setPropertyResolved(true);
        System.out.println(ctx.convertToType("handled", String.class) == null);
        System.out.println(Factory.created);
        System.out.println(ctx.convertToType(42, String.class));
        ExpressionFactory manager = ELManager.getExpressionFactory();
        System.out.println(manager == ELManager.getExpressionFactory());
        System.out.println(Factory.created);
        System.setProperty("jakarta.el.ExpressionFactory", "ignored.SecondChoice");
        try {
            ctx.convertToType("error", String.class);
        } catch (ELException ex) {
            System.out.println(ex.getMessage() + ":" + ctx.isPropertyResolved());
        }
        Properties props = new Properties();
        props.setProperty("source", "options");
        ExpressionFactory custom = ExpressionFactory.newInstance(props);
        System.out.println(custom.coerceToType(8, String.class));
        System.out.println(manager != ExpressionFactory.newInstance());
        System.out.println(Factory.created);
    }
}
