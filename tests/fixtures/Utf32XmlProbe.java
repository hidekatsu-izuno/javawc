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


    // Raw fixtures exercise XML decoding independently of Charset support.
    private static void ebcdic(SAXParser parser, XMLInputFactory factory) throws Exception {
        String[] inputs = {
            // <?xml version='1.0'?><r>é[]^!|</r>
            "4c6fa7949340a58599a28996957e7df14bf07d6f6e4c996e51babbb05a4f4c61996e",
            // <?xml version='1.0' encoding='CP037'?><r>é[]^!|</r>
            "4c6fa7949340a58599a28996957e7df14bf07d4085958396848995877e7dc3d7f0f3f77d6f6e4c996e51babbb05a4f4c61996e",
            // <?xml version='1.0' encoding='IBM500'?><r>é[]^!|</r>
            "4c6fa7949340a58599a28996957e7df14bf07d4085958396848995877e7dc9c2d4f5f0f07d6f6e4c996e514a5a5f4fbb4c61996e",
            // <?xml version='1.0' encoding='Cp1047'?><r>é[]^!|</r>
            "4c6fa7949340a58599a28996957e7df14bf07d4085958396848995877e7dc397f1f0f4f77d6f6e4c996e51adbd5f5a4f4c61996e",
            // <?xml version='1.0' encoding='BAD'?><r>é[]^!|</r>
            "4c6fa7949340a58599a28996957e7df14bf07d4085958396848995877e7dc2c1c47d6f6e4c996e51babbb05a4f4c61996e",
        };
        for (String hex : inputs) {
            byte[] data = new byte[hex.length() / 2];
            for (int i = 0; i < data.length; i++) {
                data[i] = (byte) Integer.parseInt(hex.substring(i * 2, i * 2 + 2), 16);
            }
            for (boolean split : new boolean[]{false, true}) {
                System.out.println(sax(parser, data, split, null) + "/" + stax(factory, data, split));
            }
        }
        byte[] body = {76, -103, 110, 81, -83, -67, 95, 90, 79, 76, 97, -103, 110};
        System.out.println(sax(parser, body, true, "IBM1047"));
    }

    public static void main(String[] args) throws Exception {
        SAXParser parser = SAXParserFactory.newInstance().newSAXParser();
        XMLInputFactory factory = XMLInputFactory.newFactory();
        ebcdic(parser, factory);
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
