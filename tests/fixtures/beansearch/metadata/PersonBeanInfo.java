package metadata;

import java.beans.*;
import model.Person;

public class PersonBeanInfo extends SimpleBeanInfo {
    public BeanDescriptor getBeanDescriptor() {
        BeanDescriptor descriptor = new BeanDescriptor(Person.class);
        descriptor.setDisplayName("Explicit");
        return descriptor;
    }
    public PropertyDescriptor[] getPropertyDescriptors() {
        try {
            return new PropertyDescriptor[]{new PropertyDescriptor("label", Person.class, "getName", null)};
        } catch (IntrospectionException ex) { throw new AssertionError(ex); }
    }
    public int getDefaultPropertyIndex() { return 0; }
}
