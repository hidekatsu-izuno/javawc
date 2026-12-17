import javax.management.MBeanFeatureInfo;
import javax.management.ObjectName;

public class JmxFieldProbe extends MBeanFeatureInfo {
    JmxFieldProbe() { super("original", "old"); }

    void update() {
        System.out.println(name + "/" + description);
        name = "changed";
        description = "new";
        System.out.println(getName() + "/" + getDescription());
    }

    public static void main(String[] args) throws Exception {
        new JmxFieldProbe().update();
        ObjectName wildcard = ObjectName.WILDCARD;
        System.out.println(wildcard == ObjectName.WILDCARD);
        System.out.println(wildcard.getCanonicalName());
        System.out.println(wildcard.apply(new ObjectName("demo:type=Item")));
        System.out.println(wildcard.apply(new ObjectName("demo:*")));
    }
}
