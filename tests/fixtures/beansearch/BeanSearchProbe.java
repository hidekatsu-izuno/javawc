import java.beans.*;
import model.Person;

public class BeanSearchProbe {
    public static class Editor extends PropertyEditorSupport {
        public Editor() {}
        public Editor(Object bean) { super(bean); }
    }
    public static class Fallback extends PropertyEditorSupport {}
    public static class Broken extends PropertyEditorSupport {
        public Broken() { throw new AssertionError("retried"); }
        public Broken(Object bean) { throw new IllegalArgumentException(); }
    }
    public static class Direct { public int getX() { return 1; } }
    public static class DirectBeanInfo extends SimpleBeanInfo {
        public BeanDescriptor getBeanDescriptor() {
            BeanDescriptor descriptor = new BeanDescriptor(Direct.class);
            descriptor.setDisplayName("Sibling");
            return descriptor;
        }
    }

    public static void main(String[] args) throws Exception {
        System.out.println(Introspector.getBeanInfoSearchPath()[0]);
        String[] path = {"missing", "other", "metadata"};
        Introspector.setBeanInfoSearchPath(path);
        path[2] = "changed";
        Introspector.getBeanInfoSearchPath()[2] = "modified";
        System.out.println(Introspector.getBeanInfoSearchPath()[2]);
        BeanInfo info = Introspector.getBeanInfo(Person.class);
        System.out.println(info.getBeanDescriptor().getDisplayName());
        System.out.println(info.getPropertyDescriptors().length + "/" + info.getDefaultPropertyIndex());
        System.out.println(info.getPropertyDescriptors()[0].getName());
        System.out.println(Introspector.getBeanInfo(Person.class, Introspector.IGNORE_ALL_BEANINFO)
                .getBeanDescriptor().getDisplayName());
        Introspector.setBeanInfoSearchPath(null);
        System.out.println(Introspector.getBeanInfoSearchPath().length);
        System.out.println(info == Introspector.getBeanInfo(Person.class));
        Introspector.flushFromCaches(Person.class);
        System.out.println(Introspector.getBeanInfo(Person.class).getBeanDescriptor().getDisplayName());
        System.out.println(Introspector.getBeanInfo(Direct.class).getBeanDescriptor().getDisplayName());
        Introspector.setBeanInfoSearchPath(new String[]{"accessors"});
        Introspector.flushCaches();
        System.out.println(Introspector.getBeanInfo(Person.class).getPropertyDescriptors()[0].getName());

        Person bean = new Person();
        PropertyDescriptor descriptor = new PropertyDescriptor("name", Person.class, "getName", null);
        System.out.println(descriptor.createPropertyEditor(bean) == null);
        descriptor.setPropertyEditorClass(Editor.class);
        Editor editor = (Editor) descriptor.createPropertyEditor(bean);
        System.out.println(editor.getSource() == bean);
        Editor noArg = (Editor) descriptor.createPropertyEditor(null);
        System.out.println(noArg.getSource() == noArg);
        descriptor.setPropertyEditorClass(Fallback.class);
        System.out.println(descriptor.createPropertyEditor(bean) instanceof Fallback);
        descriptor.setPropertyEditorClass(Broken.class);
        System.out.println(descriptor.createPropertyEditor(bean) == null);
        descriptor.setPropertyEditorClass(String.class);
        System.out.println(descriptor.createPropertyEditor(bean) == null);
    }
}
