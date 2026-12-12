import java.beans.BeanDescriptor;
import java.beans.BeanInfo;
import java.beans.Introspector;

public class BeanDescriptorProbe {
    public static class Sample {
        public String getLabel() { return "sample"; }
    }
    public static class Editor {}

    public static void main(String[] args) throws Exception {
        BeanDescriptor direct = new BeanDescriptor(Sample.class, Editor.class);
        System.out.println(direct.getName());
        System.out.println(direct.getDisplayName());
        System.out.println(direct.getBeanClass() == Sample.class);
        System.out.println(direct.getCustomizerClass() == Editor.class);
        System.out.println(direct);
        BeanDescriptor nested = new BeanDescriptor(java.util.Map.Entry.class);
        System.out.println(nested.getName());
        System.out.println(nested.getCustomizerClass() == null);
        BeanInfo info = Introspector.getBeanInfo(Sample.class);
        BeanDescriptor descriptor = info.getBeanDescriptor();
        System.out.println(descriptor.getBeanClass() == Sample.class);
        System.out.println(descriptor.getName());
        System.out.println(descriptor == info.getBeanDescriptor());
        descriptor.setDisplayName("new name");
        System.out.println(Introspector.getBeanInfo(Sample.class).getBeanDescriptor().getDisplayName());
        Introspector.flushFromCaches(Sample.class);
        System.out.println(Introspector.getBeanInfo(Sample.class).getBeanDescriptor().getDisplayName());
        try { new BeanDescriptor(null); throw new AssertionError(); }
        catch (NullPointerException ex) { System.out.println(ex.getClass().getSimpleName()); }
    }
}
