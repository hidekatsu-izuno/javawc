import java.util.Arrays;
import javax.management.*;
import javax.management.modelmbean.*;

public class JmxModelProbe {
    private static void invalid(DescriptorSupport descriptor, String name, Object value) {
        try {
            descriptor.setField(name, value);
            System.out.println("unexpected success");
        } catch (RuntimeOperationsException e) {
            System.out.println(e.getTargetException().getClass().getName());
        }
    }

    private static void descriptors() throws MBeanException {
        DescriptorSupport d = new DescriptorSupport("Name=Widget", "descriptorType=mbean", "mode=a=b", null, "");
        System.out.println(d.isValid() + "/" + d.getFieldValue("NAME"));
        System.out.println(Arrays.toString(d.getFieldNames()));
        System.out.println(Arrays.toString(d.getFieldValues("mode", "", null, "missing")));
        System.out.println(Arrays.toString(d.getFieldValues((String[]) null)));
        DescriptorSupport copy = new DescriptorSupport(d);
        DescriptorSupport clone = (DescriptorSupport) copy.clone();
        clone.removeField("NAME");
        System.out.println(clone.isValid() + "/" + copy.equals(d));
        ImmutableDescriptor frozen = new ImmutableDescriptor(d.getFields());
        System.out.println(d.equals(frozen) + "/" + frozen.equals(d) + "/" + (d.hashCode() == frozen.hashCode()));
        MBeanFeatureInfo info = new MBeanFeatureInfo("feature", "description", d);
        d.setField("mode", "changed");
        info.getDescriptor().removeField("mode");
        System.out.println(info.getDescriptor().getFieldValue("mode"));
        d.setFields(new String[]{"visibility", "severity", "currencyTimeLimit", "log"},
                    new Object[]{1, "6", -1L, true});
        invalid(d, "visibility", 0);
        invalid(d, "severity", "7");
        invalid(d, "currencyTimeLimit", "bad");
        invalid(d, "name", "");
        invalid(d, "log", "maybe");
        System.out.println(d.isValid() + "/" + d);
        d.setField("currencyTimeLimit", 1.5);
        System.out.println(d.isValid());
        try {
            new DescriptorSupport(0);
        } catch (RuntimeOperationsException e) {
            System.out.println(e.getTargetException().getClass().getName());
        }
    }

    public static void main(String[] args) throws MBeanException {
        descriptors();
        Exception cause = new IllegalArgumentException("bad");
        Exception[] errors = {
            new XMLParseException(), new XMLParseException("tag"), new XMLParseException(cause, "tag"),
            new InvalidTargetObjectTypeException(), new InvalidTargetObjectTypeException("type"),
            new InvalidTargetObjectTypeException(cause, "type"), new InvalidTargetObjectTypeException(null, "type")
        };
        for (Exception e : errors) System.out.println(e.getMessage() + "/" + e.getCause());
        System.out.println(ModelMBeanInfo.class.isInterface());
        System.out.println(ModelMBeanNotificationBroadcaster.class.isAssignableFrom(ModelMBean.class));
    }
}
