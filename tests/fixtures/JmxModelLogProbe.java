import javax.management.*;
import javax.management.modelmbean.*;

public class JmxModelLogProbe {
    private static ModelMBeanNotificationInfo event(String name, String log, String path) {
        Descriptor desc = new DescriptorSupport("name=" + name, "descriptorType=notification", "severity=3");
        if (log != null) desc.setField("log", log);
        if (path != null) desc.setField("logfile", path);
        return new ModelMBeanNotificationInfo(new String[]{name}, name, "event", desc);
    }

    public static void main(String[] args) throws Exception {
        String dir = args[0];
        Descriptor bean = new DescriptorSupport("name=Widget", "descriptorType=mbean",
                "log=T", "logfile=" + dir + "/main.log");
        ModelMBeanNotificationInfo[] events = {
            event("demo", null, null),
            event("disabled", "F", null),
            event("unwritable", "true", dir + "/absent/file.log"),
            event("jmx.attribute.change", "TrUe", dir + "/changes.log")
        };
        RequiredModelMBean model = new RequiredModelMBean(new ModelMBeanInfoSupport(
                "Widget", "demo", null, null, null, events, bean));
        model.addNotificationListener((n, h) -> System.out.println(n.getType() + "/" + n.getMessage()), null, null);
        for (String kind : new String[]{"demo", "disabled", "unwritable", "missing"}) {
            model.sendNotification(new Notification(kind, model, 1, 0, "通知"));
        }
        model.sendNotification(new Notification("demo", model, 2, 86400000, "second"));
        model.sendAttributeChangeNotification(new AttributeChangeNotification(
                model, 3, 2000, "update", "Count", "int", null, 42));
    }
}
