package accessors;

import java.beans.*;
import model.Person;

public class PersonBeanInfo extends SimpleBeanInfo {
    public PropertyDescriptor[] getPropertyDescriptors() {
        try {
            return new PropertyDescriptor[]{new PropertyDescriptor("years", Person.class, "getAge", null)};
        } catch (IntrospectionException ex) { throw new AssertionError(ex); }
    }
}
