import java.io.*;
import java.util.Base64;
import java.util.Arrays;
import java.util.Collections;
import javax.management.Attribute;
import javax.management.Notification;
import javax.management.ObjectName;
import javax.management.relation.RelationNotification;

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
            ObjectName owner = new ObjectName("example:type=Owner");
            ObjectName member = new ObjectName("example:type=Member");
            RelationNotification update = new RelationNotification(
                    RelationNotification.RELATION_MBEAN_UPDATE, owner, 3, 4, "updated",
                    "group1", "group", member, "members", Arrays.asList(owner, member),
                    Collections.singletonList(owner));
            update.setUserData(update);
            out.writeObject(update);
            out.writeObject(new RelationNotification(RelationNotification.RELATION_BASIC_REMOVAL,
                    owner, 4, 5, null, "group1", "group", null, Arrays.asList(member, owner)));
            RelationNotification invalid = new RelationNotification(
                    RelationNotification.RELATION_BASIC_CREATION, owner, 5, 6, "bad",
                    "group2", "group", null, null);
            invalid.setSource("invalid");
            out.writeObject(invalid);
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
            RelationNotification update = (RelationNotification) in.readObject();
            System.out.println(update.getSource() + "/" + update.getRelationId() + "/"
                    + update.getRelationTypeName() + "/" + update.getRoleName() + "/"
                    + update.getObjectName() + "/" + (update.getUserData() == update));
            update.getNewRoleValue().clear();
            System.out.println(update.getOldRoleValue() + "/" + update.getNewRoleValue());
            RelationNotification removed = (RelationNotification) in.readObject();
            System.out.println(removed.getType() + "/" + removed.getMBeansToUnregister() + "/"
                    + removed.getObjectName() + "/" + (removed.getSource() == update.getSource()));
            try {
                in.readObject();
                throw new AssertionError("invalid relation notification source");
            } catch (InvalidObjectException expected) {
                System.out.println(expected.getMessage());
            }
        }
    }
}
