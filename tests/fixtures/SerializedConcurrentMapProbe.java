import java.io.*;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.locks.ReentrantLock;

public class SerializedConcurrentMapProbe {
    static final class Tagged extends ConcurrentHashMap<String, Object> {
        private static final long serialVersionUID = 1L;
        int tag = 27;

        @Override public Object put(String key, Object value) {
            if (tag != 27) throw new AssertionError("deserializer called put");
            return super.put(key, value);
        }
    }

    static final class CompactOutput extends ObjectOutputStream {
        CompactOutput(OutputStream out) throws IOException {
            super(out);
            enableReplaceObject(true);
        }

        protected Object replaceObject(Object o) {
            if ("b".equals(o)) return "a";
            return o != null && o.getClass().getName().equals(
                    "[Ljava.util.concurrent.ConcurrentHashMap$Segment;") ? null : o;
        }
    }

    static final class TracingInput extends ObjectInputStream {
        int segments;
        int arrays;
        int syncs;

        TracingInput(InputStream in) throws IOException {
            super(in);
            enableResolveObject(true);
        }

        protected Object resolveObject(Object o) {
            if (o == null) return null;
            String type = o.getClass().getName();
            if (type.equals("java.util.concurrent.ConcurrentHashMap$Segment")) segments++;
            if (type.equals("[Ljava.util.concurrent.ConcurrentHashMap$Segment;")) arrays++;
            if (type.equals("java.util.concurrent.locks.ReentrantLock$NonfairSync")) syncs++;
            return o;
        }
    }

    public static void main(String[] args) throws Exception {
        if (args[0].equals("empty")) {
            ObjectOutputStream out = new ObjectOutputStream(System.out);
            out.writeObject(new ConcurrentHashMap<String, Object>());
            out.flush();
        } else if (args[0].equals("emit") || args[0].equals("compact")) {
            ObjectOutputStream out = args[0].equals("compact")
                    ? new CompactOutput(System.out) : new ObjectOutputStream(System.out);
            Tagged map = new Tagged();
            Object shared = new String("shared");
            map.put("self", map);
            map.put("Aa", shared);
            map.put("BB", shared);
            for (int i = 0; i < 40; i++) map.put("entry-" + i, i);
            out.writeObject(new ConcurrentHashMap<String, Object>());
            out.writeObject(map);
            out.writeObject(shared);
            out.writeObject(map);
            out.writeInt(123456);
            if (args[0].equals("compact")) {
                // Different buckets, serialized in order. Replacement collapses both keys.
                ConcurrentHashMap<String, String> duplicates = new ConcurrentHashMap<>();
                duplicates.put("a", "first");
                duplicates.put("b", "last");
                out.writeObject(duplicates);
            }
            out.flush();
        } else if (args[0].equals("read") || args[0].equals("read-compact")) {
            TracingInput in = new TracingInput(System.in);
            ConcurrentHashMap<?, ?> empty = (ConcurrentHashMap<?, ?>) in.readObject();
            Tagged map = (Tagged) in.readObject();
            Object shared = in.readObject();
            System.out.println(empty.size() + "/" + map.size() + "/" + map.tag);
            System.out.println((map == in.readObject()) + "/" + (map.get("self") == map)
                    + "/" + (map.get("Aa") == shared) + "/" + (map.get("BB") == shared));
            System.out.println(in.readInt() + "/" + in.segments + "/" + in.arrays + "/" + in.syncs);
            for (int i = 0; i < 40; i++) {
                if (!Integer.valueOf(i).equals(map.remove("entry-" + i))) throw new AssertionError(i);
            }
            map.put("new", "ok");
            System.out.println(map.mappingCount() + "/" + map.get("new"));
            if (args[0].equals("read-compact")) {
                ConcurrentHashMap<?, ?> duplicates = (ConcurrentHashMap<?, ?>) in.readObject();
                System.out.println(duplicates.size() + "/" + duplicates.get("a"));
            }
        } else if (args[0].equals("locks")) {
            ObjectOutputStream out = new ObjectOutputStream(System.out);
            for (int i = 0; i < 2; i++) {
                ReentrantLock lock = new ReentrantLock(i != 0);
                lock.lock();
                lock.lock();
                out.writeObject(lock);
                out.writeObject(lock);
                lock.unlock();
                lock.unlock();
            }
            out.flush();
        } else {
            ObjectInputStream in = new ObjectInputStream(System.in);
            for (int i = 0; i < 2; i++) {
                ReentrantLock lock = (ReentrantLock) in.readObject();
                System.out.println((in.readObject() == lock) + "/" + lock.isFair()
                        + "/" + lock.isLocked() + "/" + lock.getHoldCount() + "/" + lock.tryLock());
                lock.unlock();
            }
        }
    }
}
