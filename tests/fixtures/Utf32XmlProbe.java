import java.io.InputStream;
import java.io.ByteArrayInputStream;
import java.io.IOException;
import javax.xml.stream.XMLInputFactory;
import javax.xml.stream.XMLStreamException;
import javax.xml.stream.XMLStreamReader;
import org.xml.sax.SAXParseException;
import javax.xml.parsers.SAXParser;
import javax.xml.parsers.SAXParserFactory;
import org.xml.sax.InputSource;
import org.xml.sax.helpers.DefaultHandler;

public class Utf32XmlProbe {
    private static final class OneByteAtATime extends InputStream {
        private final byte[] bytes;
        private int position;

        OneByteAtATime(byte[] bytes) {
            this.bytes = bytes;
        }

        public int read() {
            return position == bytes.length ? -1 : bytes[position++] & 0xff;
        }

        public int read(byte[] buffer, int offset, int length) {
            if (length == 0) return 0;
            int value = read();
            if (value == -1) return -1;
            buffer[offset] = (byte) value;
            return 1;
        }
    }

    private static String parseText(SAXParser parser, InputSource source) throws Exception {
        StringBuilder text = new StringBuilder();
        parser.parse(source, new DefaultHandler() {
            public void characters(char[] chars, int start, int length) {
                text.append(new String(chars, start, length));
            }
        });
        return text.toString();
    }

    private static InputStream stream(byte[] bytes, boolean split) {
        return split ? new OneByteAtATime(bytes) : new ByteArrayInputStream(bytes);
    }

    private static String sax(SAXParser parser, byte[] bytes, boolean split, String label) throws Exception {
        InputSource source = new InputSource(stream(bytes, split));
        if (label != null) source.setEncoding(label);
        try {
            return parseText(parser, source);
        } catch (SAXParseException | IOException invalid) {
            return invalid.getClass().getName();
        }
    }

    private static String stax(XMLInputFactory factory, byte[] bytes, boolean split) throws Exception {
        try {
            XMLStreamReader reader = factory.createXMLStreamReader(stream(bytes, split));
            String result = reader.getEncoding() + "/";
            while (reader.hasNext()) {
                if (reader.next() == XMLStreamReader.CHARACTERS) result += reader.getText();
            }
            reader.close();
            return result;
        } catch (XMLStreamException invalid) {
            return "rejected";
        }
    }

    public static void main(String[] args) throws Exception {
        SAXParser parser = SAXParserFactory.newInstance().newSAXParser();
        XMLInputFactory factory = XMLInputFactory.newFactory();
        for (String name : new String[]{"UTF-32BE", "UTF-32LE"}) {
            for (String declaration : new String[]{"", "<?xml version='1.0'?>",
                    "<?xml version='1.0' encoding='ISO-10646-UCS-4'?>",
                    "<?xml version='1.0' encoding='" + name + "'?>",
                    "<?xml version='1.0' encoding='UTF-32'?>"}) {
                for (String prefix : new String[]{"", "\ufeff"}) {
                    byte[] bytes = (prefix + declaration + "<r>日本😀</r>").getBytes(name);
                    for (boolean split : new boolean[]{false, true}) {
                        System.out.println(name + "/" + declaration.length() + "/" + prefix.length()
                            + "/" + split + "/" + sax(parser, bytes, split, null)
                            + "/" + sax(parser, bytes, split, name) + "/" + stax(factory, bytes, split));
                    }
                }
            }
        }
    }
}
