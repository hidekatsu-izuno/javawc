import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.ObjectStreamClass;
import java.util.Collections;
import java.util.Map;

public final class SerializedSingletonMapProbe {
    @SuppressWarnings("unchecked")
    public static void main(String[] args) throws Exception {
        if (args[0].equals("emit")) {
            Object[] cycle = new Object[1];
            String key = new String("shared");
            Map<String, Object> map = Collections.singletonMap(key, cycle);
            cycle[0] = map;
            // The three cached views must stay out of the stream.
            map.entrySet();
            map.keySet();
            map.values();
            ObjectOutputStream out = new ObjectOutputStream(System.out);
            out.writeObject(new Object[] {map, key, cycle, map,
                    Collections.singletonMap(null, key), Collections.singletonMap(key, null)});
            out.flush();
            return;
        }
        Object[] data = (Object[]) new ObjectInputStream(System.in).readObject();
        Map<String, Object> map = (Map<String, Object>) data[0];
        ObjectStreamClass descriptor = ObjectStreamClass.lookup(map.getClass());
        System.out.println(descriptor.getSerialVersionUID() + "/" + descriptor.getFields().length);
        System.out.println((map == data[3]) + "/" + (map.get("shared") == data[2])
                + "/" + (((Object[]) data[2])[0] == map));
        System.out.println((map.keySet().iterator().next() == data[1]) + "/"
                + (map.values().iterator().next() == data[2]) + "/"
                + (map.entrySet().iterator().next().getValue() == data[2]));
        Map<?, ?> nullKey = (Map<?, ?>) data[4];
        Map<?, ?> nullValue = (Map<?, ?>) data[5];
        System.out.println((nullKey.get(null) == data[1]) + "/" + nullValue.containsKey(data[1])
                + "/" + (nullValue.get(data[1]) == null));
        try {
            map.put("shared", null);
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable");
        }
    }
}
