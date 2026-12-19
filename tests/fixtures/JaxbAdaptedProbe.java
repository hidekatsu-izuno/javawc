import jakarta.xml.bind.JAXBContext;
import jakarta.xml.bind.Marshaller;
import jakarta.xml.bind.Unmarshaller;
import jakarta.xml.bind.annotation.XmlAttribute;
import jakarta.xml.bind.annotation.XmlElement;
import jakarta.xml.bind.annotation.XmlRootElement;
import jakarta.xml.bind.annotation.adapters.CollapsedStringAdapter;
import jakarta.xml.bind.annotation.adapters.HexBinaryAdapter;
import jakarta.xml.bind.annotation.adapters.XmlAdapter;
import jakarta.xml.bind.annotation.adapters.XmlJavaTypeAdapter;
import java.io.StringReader;
import java.io.StringWriter;
import java.util.List;

public class JaxbAdaptedProbe {
    public static class Code {
        final String text;
        Code(String text) { this.text = text; }
    }

    public static class Codes extends XmlAdapter<String, Code> {
        private final String prefix;
        int calls;
        public Codes() { this("auto"); }
        Codes(String prefix) { this.prefix = prefix; }
        public Code unmarshal(String text) {
            calls++;
            return new Code(prefix + "/" + text);
        }
        public String marshal(Code code) {
            calls++;
            return prefix + "-" + code.text;
        }
    }

    public static class Wire {
        @XmlAttribute public int n;
    }

    public static class Twice extends XmlAdapter<Wire, Integer> {
        public Integer unmarshal(Wire value) { return value.n / 2; }
        public Wire marshal(Integer value) {
            Wire wire = new Wire();
            wire.n = value * 2;
            return wire;
        }
    }

    @XmlRootElement
    public static class Packet {
        @XmlAttribute @XmlJavaTypeAdapter(Codes.class) public Code id;
        @XmlJavaTypeAdapter(CollapsedStringAdapter.class) public String label;
        @XmlJavaTypeAdapter(HexBinaryAdapter.class) public byte[] bytes;
        @XmlElement(name = "ref") @XmlJavaTypeAdapter(Codes.class) public List<Code> refs;
        @XmlJavaTypeAdapter(Twice.class) public Integer scale;
    }

    static void show(Packet p) {
        System.out.println(p.id.text + "/" + p.label + "/" + p.bytes[0] + "/" + p.bytes[1]);
        System.out.println(p.refs.get(0).text + "/" + p.refs.get(1).text + "/" + p.scale);
    }

    public static void main(String[] args) throws Exception {
        JAXBContext context = JAXBContext.newInstance(Packet.class);
        Marshaller writer = context.createMarshaller();
        Unmarshaller reader = context.createUnmarshaller();
        System.out.println(writer.getAdapter(Codes.class) == null);
        Packet packet = new Packet();
        packet.id = new Code("x&y");
        packet.label = "  left  right  ";
        packet.bytes = new byte[] {10, -1};
        packet.refs = List.of(new Code("one"), new Code("two"));
        packet.scale = 11;
        StringWriter xml = new StringWriter();
        writer.marshal(packet, xml);
        System.out.println(xml.toString().contains("0AFF") + "/" + xml.toString().contains("n=\"22\""));
        show((Packet) reader.unmarshal(new StringReader(xml.toString())));

        Codes output = new Codes("out");
        Codes input = new Codes("in");
        writer.setAdapter(output);
        reader.setAdapter(Codes.class, input);
        System.out.println(writer.getAdapter(Codes.class) == output && reader.getAdapter(Codes.class) == input);
        xml = new StringWriter();
        writer.marshal(packet, xml);
        show((Packet) reader.unmarshal(new StringReader(xml.toString())));
        System.out.println(output.calls + "/" + input.calls);
        writer.setAdapter(Codes.class, null);
        reader.setAdapter(Codes.class, null);
        System.out.println(writer.getAdapter(Codes.class) == null && reader.getAdapter(Codes.class) == null);
        System.out.println(context.createMarshaller().getAdapter(Codes.class) == null);
    }
}
