package other;

public class PersonBeanInfo extends java.beans.SimpleBeanInfo {
    public java.beans.BeanDescriptor getBeanDescriptor() {
        return new java.beans.BeanDescriptor(String.class);
    }
}
