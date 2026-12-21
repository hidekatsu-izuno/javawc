import jakarta.el.*;

public class ElProviderMissingProbe {
    public static void main(String[] args) {
        String key = "jakarta.el.ExpressionFactory";
        System.setProperty(key, "missing.Factory");
        for (int i = 0; i < 2; i++) {
            try {
                ExpressionFactory.newInstance();
                throw new AssertionError("missing provider was accepted");
            } catch (ELException ex) {
                System.out.println(ex.getCause().getClass().getName());
            }
            System.clearProperty(key);
        }
    }
}
