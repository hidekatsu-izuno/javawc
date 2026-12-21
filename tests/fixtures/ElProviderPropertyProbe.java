import jakarta.el.*;
import java.util.Properties;

public class ElProviderPropertyProbe {
    public static class Factory extends ExpressionFactory {
        public Factory() { System.out.println("created"); }
        public <T> T coerceToType(Object value, Class<T> type) {
            return type.cast("property:" + value);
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

    public static void main(String[] args) {
        String key = "jakarta.el.ExpressionFactory";
        System.setProperty(key, " " + Factory.class.getName() + " ");
        if (args.length > 0) {
            // Initialize the reference JDK module reader before replacing java.home.
            ClassLoader.getSystemResource("META-INF/services/jakarta.el.ExpressionFactory");
            System.setProperty("java.home", args[0]);
            if ("file".equals(args[1])) System.setProperty(key, "missing.Factory");
            if ("invalid".equals(args[1])) {
                try {
                    ExpressionFactory.newInstance();
                    throw new AssertionError("malformed Unicode escape accepted");
                } catch (IllegalArgumentException ex) {
                    System.out.println(ex.getClass().getName());
                    return;
                }
            }
        }
        ExpressionFactory first = ExpressionFactory.newInstance(new Properties());
        System.out.println(first.coerceToType(7, String.class));
        System.clearProperty(key);
        ExpressionFactory second = ELManager.getExpressionFactory();
        System.out.println(first != second);
        System.out.println(second.coerceToType(8, String.class));
    }
}
