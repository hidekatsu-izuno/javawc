import java.io.*;
import java.rmi.MarshalledObject;
import java.rmi.RemoteException;
import java.rmi.dgc.Lease;
import java.rmi.dgc.VMID;
import java.rmi.server.ObjID;
import java.rmi.server.UID;
import java.util.Arrays;
import java.util.Base64;

public final class RmiMarshalledProbe {
    private static final class Item implements Serializable {
        private static final long serialVersionUID = 12345L;
        int number;
        Item self;
        Item(int n) { number = n; self = this; }
    }

    private static byte[] write(Object value) throws IOException {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ObjectOutputStream output = new ObjectOutputStream(bytes)) {
            output.writeObject(value);
        }
        return bytes.toByteArray();
    }

    private static Object[] read(byte[] bytes) throws Exception {
        try (ObjectInputStream input = new ObjectInputStream(new ByteArrayInputStream(bytes))) {
            return (Object[]) input.readObject();
        }
    }

    private static Object[] values() throws IOException {
        IOException cause = new IOException("nested");
        cause.setStackTrace(new StackTraceElement[0]);
        RemoteException error = new RemoteException("remote", cause);
        error.setStackTrace(new StackTraceElement[0]);
        VMID owner = new VMID();
        return new Object[] {new MarshalledObject<String>("text\u0000日本"),
                new MarshalledObject<Item>(new Item(-7)), new MarshalledObject<Object>(null),
                new MarshalledObject<UID>(new UID((short) -8)), error,
                new ObjID(-37), owner, new Lease(owner, 0x123456789L)};
    }

    private static void describe(Object[] objects) throws Exception {
        for (int i = 0; i < 4; i++) {
            MarshalledObject<?> m = (MarshalledObject<?>) objects[i];
            Object value = m.get();
            if (value instanceof Item) {
                Item item = (Item) value;
                System.out.println(m.hashCode() + "/" + item.number + "/" + (item == item.self));
            } else {
                System.out.println(m.hashCode() + "/" + value);
            }
        }
        RemoteException remote = (RemoteException) objects[4];
        System.out.println(remote.getMessage() + "/" + (remote.detail == remote.getCause()));
        Lease lease = (Lease) objects[7];
        System.out.println(objects[5].equals(new ObjID(-37)) + "/" + (objects[6] == lease.getVMID())
                + "/" + lease.getValue());
        VMID copy = new MarshalledObject<>(lease.getVMID()).get();
        System.out.println(copy.equals(lease.getVMID()) + "/" + copy.toString().equals(objects[6].toString()));
    }

    public static void main(String[] args) throws Exception {
        if (args.length != 0) {
            if ("write".equals(args[0])) {
                System.out.println(Base64.getEncoder().encodeToString(write(values())));
            } else {
                describe(read(Base64.getDecoder().decode(args[0])));
            }
            return;
        }
        MarshalledObject<Object> empty = new MarshalledObject<>(null);
        System.out.println(empty.hashCode() + "/" + (empty.get() == null) + "/" + empty.equals(new MarshalledObject<>(null)));
        byte[] data = {-128, -1, 0, 127};
        MarshalledObject<byte[]> m = new MarshalledObject<>(data);
        System.out.println(m.equals(new MarshalledObject<>(data)) + "/" + m.hashCode());
        data[0] = 5;
        byte[] restored = m.get();
        restored[1] = 5;
        System.out.println(Arrays.toString(m.get()) + "/" + (restored != m.get()));
        System.out.println(m.equals(new MarshalledObject<>(data)) + "/" + m.equals(null) + "/" + m.equals(data));
        Item item = new Item(3);
        MarshalledObject<Item> saved = new MarshalledObject<>(item);
        item.number = 7;
        Item x = saved.get();
        x.number = 9;
        System.out.println(saved.get().number + "/" + (x == x.self) + "/" + (x != saved.get()));
        describe(read(write(values())));
        try {
            new MarshalledObject<>(new Object());
            throw new AssertionError("not serializable");
        } catch (NotSerializableException expected) {
            System.out.println(expected.getMessage());
        }
    }
}
