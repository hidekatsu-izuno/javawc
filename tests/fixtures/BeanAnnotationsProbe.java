import java.beans.*;
import java.util.Arrays;

public class BeanAnnotationsProbe {
    public static class Levels {
        public static final int LOWER = 21;
        public static final int UPPER = 23;
    }
    @JavaBean(description="example", defaultProperty="level", defaultEventSet="propertyChange")
    public static class Sample extends beanconstants.Parent {
        @BeanProperty(enumerationValues={"Levels.LOWER", "Levels.UPPER", "beanconstants.Levels.LOWER"})
        public int getNested(int i) { return i; }
        public static final int LOW = 3;
        public static final int HIGH = 7;
        @BeanProperty(description="reader", expert=true, preferred=true, required=true,
                bound=false, visualUpdate=true, enumerationValues={"LOW", "HIGH"})
        public int getLevel() { return LOW; }
        @BeanProperty(description="ignored", hidden=true)
        public void setLevel(int value) {}
        @BeanProperty(hidden=true, description="writer")
        public void setTitle(String value) {}
        @BeanProperty(description="element", hidden=true, bound=false, enumerationValues={"LOW", "HIGH"})
        public int getRank(int index) { return index; }
        @BeanProperty(description="ignored", preferred=true)
        public void setRank(int index, int value) {}
        @BeanProperty(description="write only", required=true, visualUpdate=true)
        public void setEntry(int index, String value) {}
        @BeanProperty(description="bulk", preferred=true)
        public int[] getScores() { return null; }
        @BeanProperty(description="individual", expert=true, hidden=true, required=true,
                bound=false, enumerationValues={"LOW"})
        public int getScores(int index) { return LOW; }
        public int[] getValues() { return null; }
        @BeanProperty(description="indexed setter", enumerationValues={"HIGH"})
        public void setValues(int index, int value) {}
        public String[] getMismatch() { return null; }
        @BeanProperty(description="incompatible", hidden=true)
        public int getMismatch(int index) { return LOW; }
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
