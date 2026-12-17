import java.beans.Encoder;
import java.beans.Transient;

public class BeanPersistenceGraphProbe extends Encoder {
    public static class Item {
        private String label;
        public String getLabel() { return label; }
        public void setLabel(String value) { label = value; }
    }

    public static class Holder {
        private Item child = new Item();
        private Item extra;
        private String secret = "default";
        private int replacements;
        public Item getChild() { return child; }
        public void setChild(Item value) { replacements++; child = value; }
        @Transient(false)
        public Item getExtra() { return extra; }
        public void setExtra(Item value) { extra = value; }
        @Transient
        public String getSecret() { return secret; }
        public void setSecret(String value) { secret = value; }
    }

    public static void main(String[] args) {
        Holder source = new Holder();
        source.getChild().setLabel("nested");
        source.setExtra(new Item());
        source.getExtra().setLabel("added");
        source.setSecret("hidden");
        BeanPersistenceGraphProbe out = new BeanPersistenceGraphProbe();
        out.setExceptionListener(ex -> { throw new AssertionError(ex); });
        out.writeObject(source);
        Holder copy = (Holder) out.get(source);
        System.out.println(copy.getChild().getLabel() + ":" + copy.replacements);
        System.out.println(copy.getChild() == out.get(source.getChild()));
        System.out.println(copy.getExtra().getLabel() + ":" + (copy.getExtra() != source.getExtra()));
        System.out.println(copy.getSecret());

        Holder shared = new Holder();
        shared.setExtra(shared.getChild());
        out.writeObject(shared);
        Holder sharedCopy = (Holder) out.get(shared);
        System.out.println(sharedCopy.getChild() == sharedCopy.getExtra());

        Holder cleared = new Holder();
        cleared.setChild(null);
        out.writeObject(cleared);
        Holder clearedCopy = (Holder) out.get(cleared);
        System.out.println(clearedCopy.getChild() == null);
        System.out.println(clearedCopy.replacements);
    }
}
