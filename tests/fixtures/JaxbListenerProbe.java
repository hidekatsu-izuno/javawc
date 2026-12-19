import jakarta.xml.bind.JAXBContext;
import jakarta.xml.bind.JAXBElement;
import jakarta.xml.bind.Marshaller;
import jakarta.xml.bind.Unmarshaller;
import jakarta.xml.bind.annotation.XmlRootElement;
import java.io.StringReader;
import java.io.StringWriter;
import javax.xml.namespace.QName;
import javax.xml.transform.stream.StreamSource;

public class JaxbListenerProbe {
    @XmlRootElement(name="parent")
    public static class Parent {
        public Child child;
    }
    public static class Child {
        public String text;
        private void beforeMarshal(Marshaller m) { System.out.println("bean writing " + text); }
        private void afterMarshal(Marshaller m) { System.out.println("bean wrote " + text); }
        private void beforeUnmarshal(Unmarshaller u, Object parent) {
            System.out.println("bean reading " + tag(parent) + " " + text);
        }
        private void afterUnmarshal(Unmarshaller u, Object parent) {
            System.out.println("bean read " + tag(parent) + " " + text);
        }
    }
    static String tag(Object value) {
        if (value == null) return "null";
        if (value instanceof JAXBElement<?>) return "wrapper";
        if (value instanceof Child) return "child";
        if (value instanceof Parent) return "parent";
        return "other";
    }
    static class Write extends Marshaller.Listener {
        @Override public void beforeMarshal(Object bean) {
            System.out.println("writing " + tag(bean));
            if (bean instanceof Child c) c.text = "changed";
        }
        @Override public void afterMarshal(Object bean) {
            System.out.println("wrote " + tag(bean));
        }
    }
    static class Read extends Unmarshaller.Listener {
        @Override public void beforeUnmarshal(Object target, Object parent) {
            System.out.println("reading " + tag(target) + " " + tag(parent));
        }
        @Override public void afterUnmarshal(Object target, Object parent) {
            System.out.println("read " + tag(target) + " " + tag(parent));
            if (target instanceof Child child) {
                System.out.println(((Parent) parent).child == null);
                child.text += "!";
            }
        }
    }
    public static void main(String[] args) throws Exception {
        JAXBContext cx = JAXBContext.newInstance(Parent.class, Child.class);
        Marshaller m = cx.createMarshaller();
        Unmarshaller u = cx.createUnmarshaller();
        System.out.println(m.getListener() == null && u.getListener() == null);
        Write write = new Write();
        Read read = new Read();
        m.setListener(write);
        u.setListener(read);
        System.out.println(m.getListener() == write && u.getListener() == read);
        Parent p = new Parent();
        p.child = new Child();
        p.child.text = "initial";
        StringWriter out = new StringWriter();
        m.marshal(p, out);
        String xml = out.toString();
        System.out.println(((Parent)u.unmarshal(new StringReader(xml))).child.text);
        m.marshal(new JAXBElement<>(new QName("parent"), Parent.class, p), new StringWriter());
        System.out.println(u.unmarshal(new StreamSource(new StringReader(xml)), Parent.class).getValue().child.text);
        m.setListener(null);
        u.setListener(null);
        System.out.println(m.getListener() == null && u.getListener() == null);
        m.marshal(p, new StringWriter());
        System.out.println(((Parent)u.unmarshal(new StringReader(xml))).child.text);
    }
}
