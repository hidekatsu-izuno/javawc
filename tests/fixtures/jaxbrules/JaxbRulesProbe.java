package jaxbrules;

import jakarta.xml.bind.JAXBContext;
import jakarta.xml.bind.annotation.XmlRootElement;
import jakarta.xml.bind.annotation.adapters.XmlAdapter;
import jakarta.xml.bind.annotation.adapters.XmlJavaTypeAdapter;
import java.io.StringReader;
import java.io.StringWriter;
import java.util.List;

public class JaxbRulesProbe {
    @XmlJavaTypeAdapter(TypeToken.class)
    public static class Token {
        final String text;
        Token(String text) { this.text = text; }
    }

    public static abstract class Base<B, V> extends XmlAdapter<V, B> {}
    public static abstract class Text<B> extends Base<B, String> {}
    public static class TypeToken extends Text<Token> {
        String prefix() { return "type"; }
        public Token unmarshal(String value) { return new Token(prefix() + ":" + value); }
        public String marshal(Token token) { return prefix() + "-" + token.text; }
    }
    public static class PackageToken extends TypeToken {
        String prefix() { return "package"; }
    }
    public static class FieldToken extends TypeToken {
        String prefix() { return "field"; }
    }

    public static class Id {
        final int value;
        Id(int value) { this.value = value; }
    }
    public static class IdAdapter extends Base<Id, Integer> {
        public Id unmarshal(Integer n) { return new Id(n - 10); }
        public Integer marshal(Id id) { return id.value + 10; }
    }

    @XmlJavaTypeAdapter(LabelAdapter.class)
    public static class Label {
        final String text;
        Label(String text) { this.text = text; }
    }
    public static class LabelAdapter extends Text<Label> {
        public Label unmarshal(String s) { return new Label("read-" + s); }
        public String marshal(Label label) { return "write-" + label.text; }
    }

    public static class Pair extends Text<List<String>> {
        public List<String> unmarshal(String s) {
            int split = s.indexOf('/');
            return List.of(s.substring(0, split), s.substring(split + 1));
        }
        public String marshal(List<String> pair) { return pair.get(0) + "/" + pair.get(1); }
    }
    @XmlRootElement
    public static class Request {
        public Token ordinary;
        @XmlJavaTypeAdapter(FieldToken.class) public Token special;
        public Id id;
        public Label label;
        @XmlJavaTypeAdapter(Pair.class) public List<String> pair;
    }

    public static void main(String[] args) throws Exception {
        JAXBContext context = JAXBContext.newInstance(Request.class);
        Request value = new Request();
        value.ordinary = new Token("a");
        value.special = new Token("b");
        value.id = new Id(21);
        value.label = new Label("test");
        value.pair = List.of("left", "right");
        StringWriter output = new StringWriter();
        context.createMarshaller().marshal(value, output);
        String xml = output.toString();
        System.out.println(xml.contains("<pair>left/right</pair>") + "/" + xml.contains("<id>31</id>"));
        Request copy = (Request) context.createUnmarshaller().unmarshal(new StringReader(xml));
        System.out.println(copy.ordinary.text + "/" + copy.special.text);
        System.out.println(copy.id.value + "/" + copy.label.text + "/" + copy.pair);
    }
}
