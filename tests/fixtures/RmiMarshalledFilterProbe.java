import java.io.*;
import java.rmi.MarshalledObject;

public final class RmiMarshalledFilterProbe {
    private static MarshalledObject<?> read(byte[] bytes, boolean reject) throws Exception {
        try (ObjectInputStream in = new ObjectInputStream(new ByteArrayInputStream(bytes))) {
            in.setObjectInputFilter(info -> {
                if (info.serialClass() == int[].class && info.arrayLength() >= 0) {
                    System.out.println("payload/" + info.arrayLength());
                    if (reject) return ObjectInputFilter.Status.REJECTED;
                }
                return ObjectInputFilter.Status.UNDECIDED;
            });
            return (MarshalledObject<?>) in.readObject();
        }
    }

    public static void main(String[] args) throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ObjectOutputStream out = new ObjectOutputStream(bytes)) {
            out.writeObject(new MarshalledObject<>(new int[] {1, 2, 3}));
        }
        MarshalledObject<?> denied = read(bytes.toByteArray(), true);
        MarshalledObject<?> allowed = read(bytes.toByteArray(), false);
        System.out.println("closed");
        for (int i = 0; i < 2; i++) {
            try {
                denied.get();
                throw new AssertionError("inner filter skipped");
            } catch (InvalidClassException expected) {
                System.out.println("blocked");
            }
            System.out.println(((int[]) allowed.get())[2]);
        }
    }
}
