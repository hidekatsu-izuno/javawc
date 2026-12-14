package current;

import java.io.*;

public class ObjectStreamRelocationProbe {
    static final class Item implements Serializable {
        private static final long serialVersionUID = 17;
        int number = 31;
        Object self = this;

        private void readObject(ObjectInputStream in) throws IOException, ClassNotFoundException {
            ObjectInputStream.GetField fields = in.readFields();
            ObjectStreamClass descriptor = fields.getObjectStreamClass();
            System.out.println(descriptor.getName() + " " + (descriptor.forClass() == Item.class));
            number = fields.get("number", 0);
            self = fields.get("self", null);
        }
    }

    static final class Different implements Serializable {
        private static final long serialVersionUID = 17;
    }

    static final class Moved extends ObjectInputStream {
        final String mode;

        Moved(String mode) throws IOException {
            super(System.in);
            this.mode = mode;
        }

        @Override
        protected Class<?> resolveClass(ObjectStreamClass desc) throws IOException, ClassNotFoundException {
            if (desc.getName().equals("former.ObjectStreamRelocationProbe$Item")) {
                if ("wrong".equals(mode)) return Different.class;
                if ("missing".equals(mode)) return null;
                return Item.class;
            }
            if (desc.getName().equals("[Lformer.ObjectStreamRelocationProbe$Item;")) return Item[].class;
            return super.resolveClass(desc);
        }
    }

    public static void main(String[] args) throws Exception {
        if ("write".equals(args[0])) {
            try (ObjectOutputStream out = new ObjectOutputStream(System.out)) {
                Item item = new Item();
                out.writeObject(item);
                out.writeObject(new Item[] {item, new Item()});
                out.writeObject(Item.class);
            }
            return;
        }
        try (ObjectInputStream in = new Moved(args[0])) {
            Item item = (Item) in.readObject();
            Item[] items = (Item[]) in.readObject();
            System.out.println(item.number + " " + (item.self == item) + " " + (items[0] == item)
                    + " " + (items[1].self == items[1]) + " " + (in.readObject() == Item.class));
        } catch (InvalidClassException | ClassNotFoundException expected) {
            System.out.println(expected.getClass().getName());
        }
    }
}
