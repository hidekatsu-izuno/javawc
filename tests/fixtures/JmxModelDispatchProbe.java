import javax.management.*;
import javax.management.modelmbean.*;

public class JmxModelDispatchProbe {
    public static class Parent {
        public String operation() { return "parent"; }
    }
    public static final class Child extends Parent {
        public String operation() { return "child"; }
    }

    static ModelMBeanOperationInfo op(String name) {
        return new ModelMBeanOperationInfo(name, "test", null, "java.lang.Object",
                MBeanOperationInfo.ACTION);
    }

    public static void main(String[] args) throws Exception {
        ModelMBeanOperationInfo[] ops = { op("substring"), op("parseInt"), op("operation"), op("getClass") };
        RequiredModelMBean bean = new RequiredModelMBean(new ModelMBeanInfoSupport(
                "Resource", "test", null, null, ops, null));
        bean.setManagedResource("sample", "ObjectReference");
        for (int i = 1; i <= 2; i++) {
            System.out.println(bean.invoke("substring", new Object[]{i}, new String[]{"int"}));
            System.out.println(bean.invoke("java.lang.Integer.parseInt",
                    new Object[]{"1" + i}, new String[]{"java.lang.String"}));
        }
        try {
            bean.invoke("java.lang.Integer.parseInt", new Object[]{"bad"}, new String[]{"java.lang.String"});
            throw new AssertionError();
        } catch (MBeanException expected) {
            System.out.println(expected.getTargetException().getClass().getName());
        }
        bean.setManagedResource(new Child(), "ObjectReference");
        System.out.println(bean.invoke(Parent.class.getName() + ".operation", null, null));
        System.out.println(((Class<?>)bean.invoke("getClass", null, null)).getName());
        System.out.println(bean.invoke(Parent.class.getName() + ".operation", null, null));
    }
}
