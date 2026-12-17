import jakarta.el.*;
import java.math.BigDecimal;
import java.math.BigInteger;

public class ElNumericProbe {
    enum Mode {
        FAST, SMALL;
        public String toString() { return "display"; }
    }
    static class Context extends ELContext {
        public ELResolver getELResolver() { return null; }
        public FunctionMapper getFunctionMapper() { return null; }
        public VariableMapper getVariableMapper() { return null; }
    }
    static void show(Object v, Class<?> type) {
        try {
            Object value = new Context().convertToType(v, type);
            System.out.println(value instanceof Mode ? ((Mode)value).name() : String.valueOf(value));
        } catch (ELException error) {
            System.out.println("error");
        }
    }
    public static void main(String[] args) {
        show(Mode.FAST, String.class);
        show("SMALL", Mode.class);
        show("", Mode.class);
        show("small", Mode.class);
        show(3, Mode.class);
        show("12345678901234567890", BigInteger.class);
        show("", BigInteger.class);
        show("123.450", BigDecimal.class);
        show("", BigDecimal.class);
        show(new BigDecimal("-1.75"), BigInteger.class);
        show(new BigInteger("12345678901234567890"), BigDecimal.class);
        show(0.1d, BigDecimal.class);
        show(12L, BigDecimal.class);
        show(12.75d, BigInteger.class);
        show('A', BigDecimal.class);
        show("bad", BigDecimal.class);
    }
}
