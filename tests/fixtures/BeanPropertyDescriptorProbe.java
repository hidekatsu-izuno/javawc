import java.beans.FeatureDescriptor;
import java.beans.IntrospectionException;
import java.beans.Introspector;
import java.beans.PropertyChangeEvent;
import java.beans.PropertyChangeListener;
import java.beans.PropertyDescriptor;
import java.beans.Transient;
import java.lang.reflect.Method;
import java.util.Enumeration;
import java.util.TreeSet;

public class BeanPropertyDescriptorProbe {
    public static class Parent {
        private String title = "initial";
        private boolean active;
        private PropertyChangeListener listener;

        public String getTitle() { return title; }
        public void setTitle(String title) {
            String before = this.title;
            this.title = title;
            if (listener != null) {
                listener.propertyChange(new PropertyChangeEvent(this, "title", before, title));
            }
        }
        public void setTitle(Object other) { throw new AssertionError("wider overload chosen"); }
        public boolean isActive() { return active; }
        public boolean getActive() { return !active; }
        public void setActive(boolean active) { this.active = active; }
        public Number getCount() { return 1; }
        public void setCount(Number count) {}
        public String getURL() { return "url"; }
        public void setURL(String url) {}
        public void addPropertyChangeListener(PropertyChangeListener listener) { this.listener = listener; }

        public String retrieve() { return title; }
        public void replace(String value) { title = value; }
        public void setAny(Object value) {}
        public void setInteger(int value) {}
        public void readNothing() {}
        public String readWithArgument(String value) { return value; }
        public Parent fluent(String value) { title = value; return this; }
        public void setOnly(CharSequence value) {}
        public void setOnly(String value) {}
        @Transient
        public String hiddenValue() { return title; }
        @Transient(false)
        public void retainedValue(String value) { title = value; }
    }

    public static class Child extends Parent {
        public Integer getCount() { return 2; }
        public void setCount(Integer count) {}
    }

    public interface MethodShape {
        default int[] convert(String... text) throws java.io.IOException, IllegalStateException {
            return new int[] { text.length };
        }
    }

    private interface Checked {
        void run() throws Exception;
    }

    private static void invalid(Checked action) throws Exception {
        try {
            action.run();
            throw new AssertionError("expected introspection failure");
        } catch (IntrospectionException failure) {
            System.out.println(failure.getClass().getName() + ": " + failure.getMessage());
        }
    }

    private static String accessor(Method method) {
        return method == null ? "-" : method.getDeclaringClass().getSimpleName() + "." + method.getName();
    }

    private static void property(PropertyDescriptor property) {
        Class<?> type = property.getPropertyType();
        System.out.println(property.getName() + ":" + (type == null ? "-" : type.getName())
                + ":" + accessor(property.getReadMethod()) + ":" + accessor(property.getWriteMethod())
                + ":" + property.isBound() + ":" + property.isConstrained());
    }

    private static void feature() {
        FeatureDescriptor feature = new FeatureDescriptor();
        System.out.println("empty:" + feature.getDisplayName() + ":" + feature.getShortDescription()
                + ":" + feature.getValue(null));
        feature.setName("status");
        System.out.println("defaults:" + feature.getDisplayName() + ":" + feature.getShortDescription());
        feature.setDisplayName("Status");
        System.out.println("display:" + feature.getDisplayName() + ":" + feature.getShortDescription());
        feature.setShortDescription("bean state");
        feature.setExpert(true);
        feature.setHidden(true);
        feature.setPreferred(true);
        feature.setValue("group", "general");
        feature.setValue("order", 3);
        feature.setValue("order", 4);
        TreeSet<String> names = new TreeSet<>();
        Enumeration<String> keys = feature.attributeNames();
        while (keys.hasMoreElements()) {
            names.add(keys.nextElement());
        }
        System.out.println(names + ":" + feature.getValue("order") + ":" + feature.getValue("absent")
                + ":" + feature.isExpert() + ":" + feature.isHidden() + ":" + feature.isPreferred());
        System.out.println(feature);
        try {
            feature.setValue("bad", null);
        } catch (NullPointerException failure) {
            System.out.println(failure.getClass().getName());
        }
        feature.setDisplayName(null);
        feature.setShortDescription(null);
        System.out.println(feature.getDisplayName() + ":" + feature.getShortDescription());
    }

    private static void named() throws Exception {
        PropertyDescriptor title = new PropertyDescriptor("title", Child.class);
        property(title);
        property(new PropertyDescriptor("active", Child.class));
        property(new PropertyDescriptor("count", Child.class));
        property(new PropertyDescriptor("URL", Child.class));
        property(new PropertyDescriptor("logical", Child.class, "retrieve", "replace"));
        property(new PropertyDescriptor("title", Child.class, "notPresent", null));
        property(new PropertyDescriptor("title", Child.class, null, "setTitle"));
        property(new PropertyDescriptor("only", Child.class, null, "setOnly"));
        Child bean = new Child();
        bean.addPropertyChangeListener(event -> {
            event.setPropagationId("fixture");
            System.out.println("event:" + event.getPropertyName() + ":" + event.getOldValue()
                    + ":" + event.getNewValue() + ":" + (event.getSource() == bean)
                    + ":" + event.getPropagationId());
        });
        System.out.println("methods:" + title.getReadMethod().equals(Parent.class.getMethod("getTitle"))
                + ":" + title.getWriteMethod().equals(Parent.class.getMethod("setTitle", String.class)));
        bean.setTitle("updated");
        System.out.println("read:" + bean.getTitle());
        System.out.println(title);
        invalid(() -> new PropertyDescriptor("", Child.class));
        invalid(() -> new PropertyDescriptor("title", (Class<?>) null));
        invalid(() -> new PropertyDescriptor("title", Child.class, "", null));
        invalid(() -> new PropertyDescriptor("unknown", Child.class));
        invalid(() -> new PropertyDescriptor("title", Child.class, "getTitle", "fluent"));
    }

    private static void explicit() throws Exception {
        Method read = Parent.class.getMethod("getTitle");
        Method write = Parent.class.getMethod("setTitle", String.class);
        Method any = Parent.class.getMethod("setAny", Object.class);
        Method integer = Parent.class.getMethod("setInteger", int.class);
        PropertyDescriptor property = new PropertyDescriptor("title", read, write);
        property(property);
        PropertyDescriptor duplicate = new PropertyDescriptor("title", read, write);
        System.out.println("equal:" + property.equals(duplicate) + ":" + (property.hashCode() == duplicate.hashCode()));
        property.setConstrained(true);
        property.setBound(true);
        property.setPropertyEditorClass(String.class);
        System.out.println("changed:" + property.equals(duplicate) + ":" + property.getPropertyEditorClass().getName());
        invalid(() -> property.setWriteMethod(integer));
        System.out.println("preserved:" + property.getWriteMethod().getName());
        property.setWriteMethod(any);
        property(property);
        property.setReadMethod(null);
        property(property);
        property.setWriteMethod(null);
        property(property);
        invalid(() -> new PropertyDescriptor("title", Parent.class.getMethod("readNothing"), null));
        invalid(() -> new PropertyDescriptor("title", Parent.class.getMethod("readWithArgument", String.class), null));
        invalid(() -> new PropertyDescriptor("title", null, Parent.class.getMethod("readNothing")));
        property(new PropertyDescriptor("fluent", read, Parent.class.getMethod("fluent", String.class)));
        Method hidden = Parent.class.getMethod("hiddenValue");
        Method retained = Parent.class.getMethod("retainedValue", String.class);
        PropertyDescriptor annotated = new PropertyDescriptor("annotated", hidden, retained);
        PropertyDescriptor overridden = new PropertyDescriptor("annotated", read, retained);
        overridden.setReadMethod(hidden);
        System.out.println("transient:" + annotated.getValue("transient") + ":"
                + overridden.getValue("transient") + ":"
                + Transient.class.getDeclaredMethod("value").getDefaultValue());
    }

    public static void main(String[] args) throws Exception {
        feature();
        named();
        explicit();
        System.out.println("case:" + Introspector.decapitalize("URL") + ":"
                + Introspector.decapitalize("Status") + ":" + Introspector.decapitalize("Äpfel"));
        System.out.println("declared:" + PropertyDescriptor.class.getConstructor(String.class, Class.class)
                .getExceptionTypes()[0].getName() + ":"
                + PropertyDescriptor.class.getMethod("getPropertyType").getGenericReturnType().getTypeName());
        System.out.println("method-text:" + MethodShape.class.getMethod("convert", String[].class));
    }
}
