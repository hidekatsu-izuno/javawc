import jakarta.activation.DataHandler;
import jakarta.xml.bind.JAXBContext;
import jakarta.xml.bind.Marshaller;
import jakarta.xml.bind.Unmarshaller;
import jakarta.xml.bind.annotation.XmlRootElement;
import jakarta.xml.bind.attachment.AttachmentMarshaller;
import jakarta.xml.bind.attachment.AttachmentUnmarshaller;

public class JaxbAttachmentProbe {
    @XmlRootElement
    public static class Message {
        public String subject;
    }

    static class Sender extends AttachmentMarshaller {
        byte[] payload;

        @Override public String addMtomAttachment(byte[] data, int offset, int length,
                String mimeType, String namespace, String localName) {
            payload = new byte[length];
            System.arraycopy(data, offset, payload, 0, length);
            return "cid:" + localName + "/" + mimeType;
        }

        @Override public String addMtomAttachment(DataHandler handler, String namespace, String localName) {
            throw new AssertionError();
        }

        @Override public String addSwaRefAttachment(DataHandler handler) {
            throw new AssertionError();
        }
    }

    static class Receiver extends AttachmentUnmarshaller {
        final byte[] payload;

        Receiver(byte[] payload) { this.payload = payload; }

        @Override public byte[] getAttachmentAsByteArray(String cid) {
            return "cid:item/application/octet-stream".equals(cid) ? payload : null;
        }

        @Override public DataHandler getAttachmentAsDataHandler(String cid) {
            throw new AssertionError();
        }
    }

    public static void main(String[] args) throws Exception {
        JAXBContext context = JAXBContext.newInstance(Message.class);
        Marshaller writer = context.createMarshaller();
        Unmarshaller reader = context.createUnmarshaller();
        System.out.println(writer.getAttachmentMarshaller() == null);
        System.out.println(reader.getAttachmentUnmarshaller() == null);

        Sender sender = new Sender();
        writer.setAttachmentMarshaller(sender);
        AttachmentMarshaller output = writer.getAttachmentMarshaller();
        System.out.println(output == sender);
        System.out.println(output.isXOPPackage());
        String cid = output.addMtomAttachment(new byte[] {0, -1, 12, 0}, 1, 2,
                "application/octet-stream", "urn:example", "item");
        System.out.println(cid);

        Receiver receiver = new Receiver(sender.payload);
        reader.setAttachmentUnmarshaller(receiver);
        AttachmentUnmarshaller input = reader.getAttachmentUnmarshaller();
        System.out.println(input == receiver);
        System.out.println(input.isXOPPackage());
        byte[] bytes = input.getAttachmentAsByteArray(cid);
        System.out.println(bytes.length + "/" + bytes[0] + "/" + bytes[1]);
        System.out.println(input.getAttachmentAsByteArray("cid:missing") == null);

        System.out.println(context.createMarshaller().getAttachmentMarshaller() == null);
        System.out.println(context.createUnmarshaller().getAttachmentUnmarshaller() == null);
        writer.setAttachmentMarshaller(null);
        reader.setAttachmentUnmarshaller(null);
        System.out.println(writer.getAttachmentMarshaller() == null);
        System.out.println(reader.getAttachmentUnmarshaller() == null);
    }
}
