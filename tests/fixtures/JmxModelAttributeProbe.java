import javax.management.*;
import javax.management.modelmbean.*;

public class JmxModelAttributeProbe {
    private int count = 10;
    public int readCount() { return ++count; }
    public void writeCount(int value) { count = value; }

    private static ModelMBeanAttributeInfo attr(String name, String type, boolean read, boolean write,
                                                 String... settings) {
        Descriptor d = new DescriptorSupport(settings);
        d.setField("name", name);
        d.setField("descriptorType", "attribute");
        return new ModelMBeanAttributeInfo(name, type, "test", read, write, false, d);
    }
    public static void main(String[] args) throws Exception {
        ModelMBeanAttributeInfo[] attributes = {
            attr("Text", "java.lang.String", true, true, "default=empty"),
            attr("Count", "int", true, true, "getMethod=readCount", "setMethod=writeCount", "currencyTimeLimit=0"),
            attr("Live", "int", true, false, "getMethod=readCount"),
            attr("Broken", "int", true, true, "value=bad"),
            attr("Secret", "java.lang.String", false, true),
            attr("NoSetter", "int", true, true, "getMethod=readCount"),
            attr("Missing", "int", true, false, "getMethod=unknown")
        };
        ModelMBeanOperationInfo[] operations = {
            new ModelMBeanOperationInfo("readCount", "read", null, "int", MBeanOperationInfo.INFO),
            new ModelMBeanOperationInfo("writeCount", "write", new MBeanParameterInfo[]{
                new MBeanParameterInfo("arg", "int", "value")}, "void", MBeanOperationInfo.ACTION)
        };
        RequiredModelMBean bean = new RequiredModelMBean(new ModelMBeanInfoSupport(
                "Widget", "demo", attributes, null, operations, null));
        bean.setManagedResource(new JmxModelAttributeProbe(), "objectReference");
        bean.addAttributeChangeNotificationListener((n,h) -> {
            AttributeChangeNotification a = (AttributeChangeNotification)n;
            System.out.println(a.getAttributeName() + "/" + a.getOldValue() + "/" + a.getNewValue());
        }, null, null);
        DynamicMBean model = bean;
        System.out.println(model.getAttribute("Text"));
        model.setAttribute(new Attribute("Text", "hello"));
        System.out.println(model.getAttribute("Count") + "/" + model.getAttribute("Count"));
        model.setAttribute(new Attribute("Count", 50));
        System.out.println(model.getAttribute("Count") + "/" + model.getAttribute("Live"));
        AttributeList changes = new AttributeList();
        changes.add(new Attribute("Text", null));
        changes.add(new Attribute("bad", 3));
        changes.add(new Attribute("Secret", "ok"));
        System.out.println(model.setAttributes(changes));
        System.out.println(model.getAttributes(new String[]{"Text","bad","Secret","Live","Count","Text","Broken"}));
        for (int i = 0; i < 12; i++) {
            try {
                switch (i) {
                    case 0: bean.getAttribute(null); break;
                    case 1: model.setAttribute(null); break;
                    case 2: model.getAttributes(null); break;
                    case 3: model.setAttributes(null); break;
                    case 4: model.getAttribute("bad"); break;
                    case 5: bean.getAttribute("Secret"); break;
                    case 6: model.setAttribute(new Attribute("bad", 2)); break;
                    case 7: bean.setAttribute(new Attribute("Live", 2)); break;
                    case 8: model.getAttribute("Broken"); break;
                    case 9: model.setAttribute(new Attribute("Text", 2)); break;
                    case 10: model.setAttribute(new Attribute("NoSetter", 3)); break;
                    case 11: model.getAttribute("Missing"); break;
                }
                throw new AssertionError(i);
            } catch (Exception e) {
                System.out.println(i + "/" + e + "/" + e.getCause());
            }
        }
        MBeanServer server = MBeanServerFactory.newMBeanServer();
        ObjectName name = new ObjectName("test:type=Widget");
        server.registerMBean(bean, name);
        try {
            bean.setAttribute(new Attribute("NoSetter", 3));
            throw new AssertionError();
        } catch (MBeanException e) {
            System.out.println(e.getTargetException());
        }
        server.unregisterMBean(name);
    }
}
