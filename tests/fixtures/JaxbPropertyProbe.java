import jakarta.xml.bind.JAXBContext;
import jakarta.xml.bind.annotation.XmlAccessType;
import jakarta.xml.bind.annotation.XmlAccessorType;
import jakarta.xml.bind.annotation.XmlAttribute;
import jakarta.xml.bind.annotation.XmlElement;
import jakarta.xml.bind.annotation.XmlElementWrapper;
import jakarta.xml.bind.annotation.XmlRootElement;
import jakarta.xml.bind.annotation.XmlTransient;
import jakarta.xml.bind.annotation.XmlType;
import jakarta.xml.bind.annotation.XmlValue;
import jakarta.xml.bind.annotation.adapters.CollapsedStringAdapter;
import jakarta.xml.bind.annotation.adapters.XmlJavaTypeAdapter;
import java.io.StringReader;
import java.io.StringWriter;
import java.util.ArrayList;
import java.util.List;

public class JaxbPropertyProbe {
    @XmlAccessorType(XmlAccessType.PROPERTY)
    public static class Parent {
        private int sequence;
        @XmlAttribute(name = "seq")
        public int getSequence() { return sequence; }
        public void setSequence(int n) { sequence = n + 10; }
        public int ignoredField = 123;
    }

    @XmlRootElement
    @XmlType(propOrder = {"URL", "enabled", "items", "memo"})
    public static class Bean extends Parent {
        private String url;
        private boolean enabled;
        private List<String> values = new ArrayList<>();
        private Memo memo;
        private int called;

        @Override public int getSequence() { return super.getSequence() * 2; }

        public String getURL() { return "out-" + url; }
        @XmlElement(name = "link")
        public void setURL(String value) { url = "in-" + value; called++; }
        public void setURL(int n) { throw new AssertionError(); }
        public boolean isEnabled() { return enabled; }
        public void setEnabled(boolean value) { enabled = value; called++; }

        @XmlElementWrapper(name = "all")
        @XmlElement(name = "item")
        public List<String> getItems() { return values; }

        public Memo getMemo() { return memo; }
        public void setMemo(Memo m) { memo = m; called++; }

        @XmlTransient public int getHidden() { throw new AssertionError(); }
        public void setHidden(int hidden) { throw new AssertionError(); }

        void print() {
            System.out.println(getSequence() + "/" + url + "/" + enabled + "/" + values);
            System.out.println(memo.text + "/" + called);
        }
    }

    @XmlAccessorType(XmlAccessType.NONE)
    public static class Memo {
        private String text;
        @XmlValue
        @XmlJavaTypeAdapter(CollapsedStringAdapter.class)
        public String getMessage() { return text; }
        public void setMessage(String s) { text = "received:" + s; }
        public String getSkipped() { throw new AssertionError(); }
        public void setSkipped(String s) { throw new AssertionError(); }
    }

    @XmlRootElement
    public static class DefaultBean {
        public String code;
        private int number;
        public int getNumber() { return number + 1; }
        public void setNumber(int n) { number = n * 3; }
    }

    public static void main(String[] args) throws Exception {
        JAXBContext context = JAXBContext.newInstance(Bean.class, DefaultBean.class);
        var writer = context.createMarshaller();
        var reader = context.createUnmarshaller();
        Bean bean = new Bean();
        bean.setSequence(5);
        bean.url = "one&two";
        bean.enabled = true;
        bean.values.add("A");
        bean.values.add("B");
        bean.memo = new Memo();
        bean.memo.text = "  hello  world  ";
        StringWriter output = new StringWriter();
        writer.marshal(bean, output);
        String xml = output.toString();
        System.out.println(xml.contains("seq=\"30\"") + "/" + xml.contains("ignoredField")
                + "/" + xml.contains("<link>out-one&amp;two</link>"));
        ((Bean) reader.unmarshal(new StringReader(xml))).print();
        ((Bean) reader.unmarshal(new StringReader("<bean seq='2'><link>external</link>"
                + "<enabled>true</enabled><all><item>X</item></all><memo>raw</memo></bean>"))).print();
        DefaultBean value = new DefaultBean();
        value.code = "abc";
        value.number = 4;
        output = new StringWriter();
        writer.marshal(value, output);
        DefaultBean copy = (DefaultBean) reader.unmarshal(new StringReader(output.toString()));
        System.out.println(copy.code + "/" + copy.number);
    }
}
