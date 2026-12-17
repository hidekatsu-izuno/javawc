import java.beans.DefaultPersistenceDelegate;
import java.beans.Encoder;
import java.beans.ExceptionListener;
import java.beans.Expression;

public class BeanPersistenceProbe extends DefaultPersistenceDelegate implements ExceptionListener {
    public static class Sample {
        public void setSecret(String value) { }
        public String getBroken() { throw new IllegalArgumentException("broken"); }
        public String getLabel() { return "survived"; }
    }

    public BeanPersistenceProbe() {
        super(new String[] {null, "missing", "secret", "broken", "label"});
    }

    public void exceptionThrown(Exception e) {
        System.out.println(e.getClass().getName());
        if (e instanceof IllegalArgumentException || e instanceof IllegalStateException) {
            System.out.println(e.getMessage());
        }
    }

    public static void main(String[] args) {
        BeanPersistenceProbe delegate = new BeanPersistenceProbe();
        Encoder encoder = new Encoder();
        encoder.setExceptionListener(delegate);
        Expression result = delegate.instantiate(new Sample(), encoder);
        System.out.println(result.getMethodName());
        for (Object value : result.getArguments()) {
            System.out.println(value);
        }
    }
}
