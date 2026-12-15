import javax.management.*;
import javax.management.modelmbean.*;

public class JmxModelOperationProbe {
    public static class Resource {
        int counter;
        public Resource(int initial) { counter = initial; }
        public int next() { return ++counter; }
        public int once() { return ++counter; }
        public int fresh() { return ++counter; }
        public int expire() { return ++counter; }
        public int other() { return ++counter; }
        public String combine(int n, String s) { return n + "/" + s; }
        public void fail() { throw new IllegalStateException("failed"); }
        public void checked() throws Exception { throw new Exception("checked"); }
        public void fatal() { throw new AssertionError("fatal"); }
    }

    private static ModelMBeanOperationInfo op(String name, String limit, Object value) {
        Descriptor desc = new DescriptorSupport("name=" + name, "descriptorType=operation");
        if (limit != null) desc.setField("currencyTimeLimit", limit);
        if (value != null) {
            desc.setField("value", value);
            desc.setField("lastUpdatedTimeStamp", "1");
        }
        return new ModelMBeanOperationInfo(name, "operation", null, "java.lang.Object",
                MBeanOperationInfo.ACTION, desc);
    }

    public static void main(String[] args) throws Exception {
        ModelMBeanOperationInfo other = op("other", "-1", null);
        Descriptor override = other.getDescriptor();
        override.setField("targetObject", new Resource(90));
        other.setDescriptor(override);
        ModelMBeanOperationInfo[] operations = {
            op("next", "-1", 555), op("once", null, null), op("fresh", "0", 800),
            op("expire", "180", 222), other, op("combine", "-1", null),
            op("fail", null, null), op("fatal", null, null), op("checked", null, null),
            op("absent", null, null), op("getMBeanInfo", "-1", null)
        };
        RequiredModelMBean bean = new RequiredModelMBean(new ModelMBeanInfoSupport(
                "Widget", "demo", null, null, operations, null,
                new DescriptorSupport("name=Widget", "descriptorType=mbean", "currencyTimeLimit=0")));
        DynamicMBean model = bean;
        System.out.println(model.invoke("fresh", null, null));
        System.out.println(((MBeanInfo) model.invoke("getMBeanInfo", null, null)).getClassName());
        try {
            model.invoke("next", null, null);
            throw new AssertionError();
        } catch (MBeanException e) {
            System.out.println(e.getMessage() + "/" + e.getTargetException());
        }
        bean.setManagedResource(new Resource(0), "objectReference");
        for (String name : new String[]{"next", "once", "expire", "other"}) {
            System.out.println(name + "/" + model.invoke(name, null, null) + "/"
                    + model.invoke(name + "()", new Object[0], new String[0]));
            Descriptor desc = ((ModelMBeanInfo) model.getMBeanInfo()).getDescriptor(name, "operation");
            System.out.println(desc.getFieldValue("value") + "/" + (desc.getFieldValue("lastUpdatedTimeStamp") != null));
        }
        System.out.println(model.invoke(Resource.class.getName() + ".combine", new Object[]{7, "ok"},
                new String[]{"int", "java.lang.String"}));
        for (String name : new String[]{null, "unknown", "absent", "fail", "checked", "fatal",
                "Invalid.next", "combine"}) {
            try {
                model.invoke(name, null, "combine".equals(name) ? new String[]{"BadParameter"} : null);
                throw new AssertionError(name);
            } catch (RuntimeOperationsException | ReflectionException | MBeanException | RuntimeErrorException e) {
                System.out.println(e.getClass().getName() + "/" + e.getMessage() + "/" + e.getCause().getClass().getName());
            }
        }
    }
}
