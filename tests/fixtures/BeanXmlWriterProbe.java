import java.beans.XMLEncoder;
import java.io.ByteArrayOutputStream;
import java.util.ArrayList;

public class BeanXmlWriterProbe {
    public static class Item {
        private String label;
        private int count;
        private Item parent;
        public String getLabel() { return label; }
        public void setLabel(String value) { label = value; }
        public int getCount() { return count; }
        public void setCount(int value) { count = value; }
        public Item getParent() { return parent; }
        public void setParent(Item value) { parent = value; }
    }

    public static void main(String[] args) throws Exception {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        Item item = new Item();
        item.setLabel("A < & > ' \" \r \u0000 語");
        item.setCount(123);
        item.setParent(item);
        ArrayList<Object> list = new ArrayList<>();
        list.add(item);
        list.add(item);
        list.add(null);
        list.add(new int[]{3, 4});
        XMLEncoder encoder = new XMLEncoder(out);
        encoder.setOwner(new Object());
        if (encoder.getOwner() == null) throw new AssertionError();
        encoder.writeObject(list);
        encoder.writeObject(item);
        encoder.flush();
        encoder.writeObject("after flush");
        encoder.close();
        System.out.print(out.toString("UTF-8"));
    }
}
