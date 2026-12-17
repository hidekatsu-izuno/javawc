import java.beans.XMLDecoder;
import java.io.FileInputStream;
import java.util.List;

public class BeanXmlCheck {
    public static void main(String[] args) throws Exception {
        try (XMLDecoder xml = new XMLDecoder(new FileInputStream(args[0]))) {
            xml.setExceptionListener(ex -> { throw new AssertionError(ex); });
            List<?> values = (List<?>) xml.readObject();
            BeanXmlWriterProbe.Item item = (BeanXmlWriterProbe.Item) xml.readObject();
            if (values.size() != 4 || values.get(0) != item || values.get(1) != item ||
                    values.get(2) != null || item.getParent() != item) throw new AssertionError();
            System.out.println(item.getLabel());
            System.out.println(item.getCount());
            System.out.println(java.util.Arrays.toString((int[]) values.get(3)));
            System.out.println(xml.readObject());
        }
    }
}
