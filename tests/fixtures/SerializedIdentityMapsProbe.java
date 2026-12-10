import java.io.IOException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.ObjectStreamClass;
import java.io.ObjectStreamField;
import java.io.Serializable;
import java.io.StreamCorruptedException;
import java.util.IdentityHashMap;
import java.util.Set;
import java.util.Map;

public final class SerializedIdentityMapsProbe {
    private static final class PrivateMap extends IdentityHashMap<Object, Object> {
        private static final long serialVersionUID = 1L;
        Object marker;

        void add(Object key, Object value) {
            super.put(key, value);
        }

        int originalSize() {
            return super.size();
        }

        @Override
        public Object put(Object key, Object value) {
            throw new AssertionError("Serialization called virtual put");
        }

        @Override
        public int size() {
            throw new AssertionError("Serialization called virtual size");
        }

        @Override
        public Set<Map.Entry<Object, Object>> entrySet() {
            throw new AssertionError("Serialization called virtual entrySet");
        }
    }

    private static final class Marker implements Serializable {
        private static final long serialVersionUID = 2L;
        PrivateMap owner;
        transient int sizeDuringRead;

        private void readObject(ObjectInputStream input) throws IOException, ClassNotFoundException {
            input.defaultReadObject();
            sizeDuringRead = owner.originalSize();
        }
    }

    private static Object[] graph() {
        PrivateMap map = new PrivateMap();
        Marker marker = new Marker();
        marker.owner = map;
        map.marker = marker;
        String left = new String("equal");
        String right = new String("equal");
        map.add(left, marker);
        map.add(right, left);
        map.add(null, map);
        map.add(map, null);
        return new Object[] { map, left, right, marker };
    }

    private static void inspect(Object[] graph) {
        PrivateMap map = (PrivateMap) graph[0];
        String left = (String) graph[1];
        String right = (String) graph[2];
        Marker marker = (Marker) graph[3];
        System.out.println("size " + map.originalSize() + " while reading " + marker.sizeDuringRead);
        System.out.println("keys " + left.equals(right) + " " + (left != right)
                + " " + !map.containsKey(new String("equal")));
        System.out.println("values " + (map.get(left) == marker) + " " + (map.get(right) == left)
                + " " + (map.get(null) == map) + " " + (map.containsKey(map) && map.get(map) == null));
        System.out.println("aliases " + (map.marker == marker) + " " + (marker.owner == map));

        ObjectStreamClass descriptor = ObjectStreamClass.lookup(IdentityHashMap.class);
        System.out.println(descriptor.getName() + " " + descriptor.getSerialVersionUID());
        for (ObjectStreamField field : descriptor.getFields()) {
            System.out.println(field.getName() + " " + field.getTypeCode());
        }
    }

    public static void main(String[] args) throws Exception {
        String mode = args[0];
        if (mode.equals("read")) {
            ObjectInputStream input = new ObjectInputStream(System.in);
            inspect((Object[]) input.readObject());
            return;
        }
        if (mode.equals("read-invalid")) {
            ObjectInputStream input = new ObjectInputStream(System.in);
            try {
                input.readObject();
                throw new AssertionError("Accepted invalid mapping data");
            } catch (StreamCorruptedException expected) {
                System.out.println(expected.getClass().getName() + " " + expected.getMessage());
            }
            return;
        }
        Object value;
        if (mode.equals("emit")) {
            value = graph();
        } else {
            IdentityHashMap<String, Object> map = new IdentityHashMap<String, Object>();
            if (mode.equals("emit-single")) {
                map.put(null, "single");
            } else if (mode.equals("emit-malformed-base")) {
                map.put(new String("first-key"), null);
                map.put(new String("second-key"), null);
            }
            value = map;
        }
        ObjectOutputStream output = new ObjectOutputStream(System.out);
        output.writeObject(value);
        output.flush();
    }
}
