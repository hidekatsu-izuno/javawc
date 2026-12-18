import jakarta.el.*;
import java.beans.*;

public class ElCustomBeanProbe {
    public static class Bean {
        private String text = "original";
        public String readText() { return text; }
        public void replaceText(String value) { text = value; }
    }
    public static class BeanBeanInfo extends SimpleBeanInfo {
        public PropertyDescriptor[] getPropertyDescriptors() {
            try {
                return new PropertyDescriptor[] {
                    new PropertyDescriptor("text", Bean.class, "readText", "replaceText")
                };
            } catch (IntrospectionException ex) {
                throw new AssertionError(ex);
            }
        }
    }
    static class Context extends ELContext {
        public ELResolver getELResolver() { return null; }
        public FunctionMapper getFunctionMapper() { return null; }
        public VariableMapper getVariableMapper() { return null; }
    }
    public static void main(String[] args) {
        ELContext context = new Context();
        BeanELResolver resolver = new BeanELResolver();
        Bean bean = new Bean();
        System.out.println(resolver.getValue(context, bean, "text"));
        resolver.setValue(context, bean, "text", "updated");
        System.out.println(resolver.getValue(context, bean, "text"));
    }
}
