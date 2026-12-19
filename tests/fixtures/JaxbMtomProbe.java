import java.io.StringReader;
import java.io.StringWriter;
import jakarta.activation.DataHandler;
import jakarta.xml.bind.JAXBContext;
import jakarta.xml.bind.Marshaller;
import jakarta.xml.bind.Unmarshaller;
import jakarta.xml.bind.annotation.XmlInlineBinaryData;
import jakarta.xml.bind.annotation.XmlMimeType;
import jakarta.xml.bind.annotation.XmlRootElement;
import jakarta.xml.bind.attachment.AttachmentMarshaller;
import jakarta.xml.bind.attachment.AttachmentUnmarshaller;

public class JaxbMtomProbe {
    @XmlRootElement
    public static class Packet {
        @XmlMimeType("image/png") public byte[] picture;
        @XmlInlineBinaryData public byte[] inline;
        public byte[] fallback;
        public String tail;
    }

    static class Output extends AttachmentMarshaller {
        byte[] sent;
        @Override public boolean isXOPPackage() { return true; }
        @Override public String addMtomAttachment(byte[] data, int start, int size,
                String mime, String ns, String name) {
            System.out.println(name + ":" + mime + ":" + size);
            if (!"picture".equals(name)) return null;
            sent = new byte[size];
            System.arraycopy(data, start, sent, 0, size);
            return "cid:png-123";
        }
        @Override public String addMtomAttachment(DataHandler data, String ns, String name) {
            throw new AssertionError();
        }
        @Override public String addSwaRefAttachment(DataHandler data) { throw new AssertionError(); }
    }

    // Supply a readable stream without relying on a system MIME provider.
    static class Bytes extends DataHandler {
        private final byte[] bytes;
        Bytes(byte[] bytes) {
            super(bytes, "image/png");
            this.bytes = bytes;
        }
        @Override public java.io.InputStream getInputStream() {
            return new java.io.ByteArrayInputStream(bytes);
        }
    }

    static class Input extends AttachmentUnmarshaller {
        byte[] received;
        @Override public boolean isXOPPackage() { return true; }
        @Override public DataHandler getAttachmentAsDataHandler(String cid) {
            System.out.println(cid);
            return new Bytes(received);
        }
        @Override public byte[] getAttachmentAsByteArray(String cid) { throw new AssertionError(); }
    }

    public static void main(String[] args) throws Exception {
        JAXBContext context = JAXBContext.newInstance(Packet.class);
        Packet packet = new Packet();
        packet.picture = new byte[]{1, 2, -1};
        packet.inline = new byte[]{4, 5};
        packet.fallback = new byte[]{6, 7};
        packet.tail = "after";
        Output output = new Output();
        Marshaller writer = context.createMarshaller();
        writer.setAttachmentMarshaller(output);
        StringWriter xml = new StringWriter();
        writer.marshal(packet, xml);
        String document = xml.toString();
        System.out.println(document.contains("http://www.w3.org/2004/08/xop/include"));
        System.out.println(document.contains("href=\"cid:png-123\""));
        System.out.println(document.contains("BAU=") + ":" + document.contains("Bgc="));
        Input input = new Input();
        input.received = output.sent;
        Unmarshaller reader = context.createUnmarshaller();
        reader.setAttachmentUnmarshaller(input);
        Packet copy = (Packet)reader.unmarshal(new StringReader(document));
        System.out.println(copy.picture.length + ":" + copy.picture[2] + ":" +
            copy.inline[1] + ":" + copy.fallback[0] + ":" + copy.tail);
    }
}
