import java.io.*;
import java.util.Base64;
import javax.management.Attribute;
import javax.management.Notification;
import javax.management.ObjectName;

public final class JmxWireProbe {
    private static byte[] write() throws Exception {
        Notification event = new Notification("test.change", "initial", -9L, 1L << 36, "変更");
        Attribute source = new Attribute("source", null);
        event.setSource(source);
        event.setUserData(new Attribute("event", event));
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ObjectOutputStream out = new ObjectOutputStream(bytes)) {
            out.writeObject(event);
            out.writeObject(source);
            out.writeObject(new ObjectName("example:z=9,a=hello,*"));
        }
        return bytes.toByteArray();
    }

    public static void main(String[] args) throws Exception {
        if (args.length > 0 && args[0].equals("write")) {
            System.out.println(Base64.getEncoder().encodeToString(write()));
            return;
        }
        byte[] bytes = args.length == 0 ? write() : Base64.getDecoder().decode(args[0]);
        try (ObjectInputStream in = new ObjectInputStream(new ByteArrayInputStream(bytes))) {
            Notification event = (Notification) in.readObject();
            Attribute source = (Attribute) in.readObject();
            ObjectName name = (ObjectName) in.readObject();
            System.out.println(name + "/" + name.getCanonicalName() + "/" + name.isPattern());
            Attribute data = (Attribute) event.getUserData();
            System.out.println(event.getType() + "/" + event.getSequenceNumber()
                    + "/" + event.getTimeStamp() + "/" + event.getMessage());
            System.out.println(source.getName() + "/" + source.getValue()
                    + "/" + (event.getSource() == source));
            System.out.println(data.getName() + "/" + (data.getValue() == event));
        }
    }
}
