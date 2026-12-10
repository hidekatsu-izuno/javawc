import java.beans.BeanInfo;
import java.beans.IntrospectionException;
import java.beans.Introspector;
import java.beans.PropertyChangeEvent;
import java.beans.PropertyChangeListener;
import java.beans.PropertyDescriptor;
import java.beans.PropertyVetoException;
import java.beans.Transient;
import java.lang.reflect.Method;

public class BeanInfoProbe {
    public static class Parent {
        public String getTitle() { return "title"; }
        public void setTitle(String value) {}
        public void setTitle(Object value) {}
        public Number getCount() { return 1; }
        public void setCount(Number value) {}
        public void addPropertyChangeListener(PropertyChangeListener listener) {}
        public void removePropertyChangeListener(PropertyChangeListener listener) {}
    }

    public interface DefaultProperty {
        default String getDefaultName() { return "default"; }
    }

    public static class Child extends Parent implements DefaultProperty {
        public Integer getCount() { return 2; }
        public void setCount(Integer value) {}
        public boolean isReady() { return true; }
        public boolean getReady() { return false; }
        public void setReady(boolean value) {}
        public Boolean isBoxed() { return false; }
        public void setBoxed(Boolean value) {}
        public Number getNarrow() { return 3; }
        public void setNarrow(Integer value) {}
        public String getWide() { return "wide"; }
        public void setWide(Object value) {}
        public String getSecret() { return "secret"; }
        @Transient
        public void setSecret(String value) {}
        public static String getStatic() { return "static"; }
        public static void setStatic(String value) {}
        public Child setFluent(String value) { return this; }
        public void setArray(int[] value) {}
        public String getlower() { return "lower"; }
        public String getURL() { return "URL"; }
        public String getUrl() { return "Url"; }
        public void setOdd(int value) {}
        public String getOdd() { return "odd"; }
        public int getQuantity() { return 4; }
        public void setQuantity(int value) throws PropertyVetoException {
            if (value < 0) {
                throw new PropertyVetoException("negative", new PropertyChangeEvent(this, "quantity", 4, value));
            }
        }
    }

    public static class Unbound {
        public String getName() { return "unbound"; }
        public void setName(String value) {}
        public void addPropertyChangeListener(PropertyChangeListener listener) {}
    }

    private static String describe(Method method) {
        if (method == null) {
            return "-";
        }
        Class<?> type = method.getParameterCount() == 0
                ? method.getReturnType() : method.getParameterTypes()[0];
        return method.getDeclaringClass().getSimpleName() + "." + method.getName() + ":" + type.getName();
    }

    private static void enumerate(Class<?> bean) throws IntrospectionException {
        BeanInfo info = Introspector.getBeanInfo(bean);
        PropertyDescriptor[] descriptors = info.getPropertyDescriptors();
        System.out.println(bean.getSimpleName() + ":" + info.getClass().getName() + ":" + descriptors.length);
        for (PropertyDescriptor property : descriptors) {
            System.out.println(property.getName() + ":" + property.getPropertyType().getName()
                    + ":" + describe(property.getReadMethod()) + ":" + describe(property.getWriteMethod())
                    + ":" + property.isBound() + ":" + property.isConstrained()
                    + ":" + property.getValue("transient"));
        }
    }

    public static void main(String[] args) throws Exception {
        enumerate(Child.class);
        enumerate(Unbound.class);
        enumerate(DefaultProperty.class);
        try {
            new Child().setQuantity(-1);
        } catch (PropertyVetoException failure) {
            System.out.println(failure.getMessage() + ":" + failure.getPropertyChangeEvent().getPropertyName());
        }
        System.out.println(Introspector.class.getMethod("getBeanInfo", Class.class)
                .getExceptionTypes()[0].getName());
        try {
            Introspector.getBeanInfo((Class<?>) null);
        } catch (NullPointerException failure) {
            System.out.println(failure.getClass().getName());
        }
    }
}
