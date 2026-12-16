import java.beans.*;
import java.util.Arrays;

public class BeanAnnotationsProbe {
    @JavaBean(description="example", defaultProperty="level", defaultEventSet="propertyChange")
    public static class Sample {
        public static final int LOW = 3;
        public static final int HIGH = 7;
        @BeanProperty(description="reader", expert=true, preferred=true, required=true,
                bound=false, visualUpdate=true, enumerationValues={"LOW", "HIGH"})
        public int getLevel() { return LOW; }
        @BeanProperty(description="ignored", hidden=true)
        public void setLevel(int value) {}
        @BeanProperty(hidden=true, description="writer")
        public void setTitle(String value) {}
        public void addPropertyChangeListener(PropertyChangeListener listener) {}
        public void removePropertyChangeListener(PropertyChangeListener listener) {}
    }

    public static void main(String[] args) throws Exception {
        JavaBean bean = Sample.class.getAnnotation(JavaBean.class);
        System.out.println(bean.description() + ":" + bean.defaultProperty() + ":" + bean.defaultEventSet());
        BeanProperty ann = Sample.class.getMethod("setTitle", String.class).getAnnotation(BeanProperty.class);
        System.out.println(ann.bound() + ":" + ann.hidden() + ":" + ann.expert() + ":" + ann.enumerationValues().length);
        BeanDescriptor direct = new BeanDescriptor(Sample.class);
        System.out.println(direct.isPreferred() + ":" + direct.getShortDescription());
        BeanInfo info = Introspector.getBeanInfo(Sample.class, Object.class);
        System.out.println(info.getPropertyDescriptors()[info.getDefaultPropertyIndex()].getName());
        System.out.println(info.getEventSetDescriptors()[info.getDefaultEventIndex()].getName());
        for (PropertyDescriptor property : info.getPropertyDescriptors()) {
            System.out.println(property.getName() + ":" + property.getShortDescription()
                    + ":" + property.isBound() + ":" + property.isExpert()
                    + ":" + property.isPreferred() + ":" + property.isHidden()
                    + ":" + property.getValue("required") + ":" + property.getValue("visualUpdate")
                    + ":" + Arrays.toString((Object[]) property.getValue("enumerationValues")));
        }
    }
}
