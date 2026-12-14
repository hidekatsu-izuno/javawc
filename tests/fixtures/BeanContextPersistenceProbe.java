import java.beans.beancontext.BeanContextSupport;
import java.io.*;
import java.util.*;

@SuppressWarnings("removal")
public class BeanContextPersistenceProbe extends BeanContextSupport {
    void roundTrip() throws Exception {
        ByteArrayOutputStream buffer = new ByteArrayOutputStream();
        try (ObjectOutputStream out = new ObjectOutputStream(buffer)) {
            serialize(out, Arrays.asList("a", new Object(), null, "b"));
            serialize(out, Collections.emptyList());
            writeChildren(out);
            out.writeInt(42);
        }
        try (ObjectInputStream in = new ObjectInputStream(new ByteArrayInputStream(buffer.toByteArray()))) {
            List<Object> result = new ArrayList<>();
            deserialize(in, result);
            System.out.println(result.size());
            System.out.println(result.get(0));
            System.out.println(result.get(1));
            deserialize(in, result);
            readChildren(in);
            System.out.println(result.size());
            System.out.println(in.readInt());
        }
    }

    public static void main(String[] args) throws Exception {
        new BeanContextPersistenceProbe().roundTrip();
    }
}
