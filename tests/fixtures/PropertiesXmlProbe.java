import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.UnsupportedEncodingException;
import java.nio.charset.StandardCharsets;
import java.util.InvalidPropertiesFormatException;
import java.util.Properties;

public final class PropertiesXmlProbe {
    private static final String DTD = "<!DOCTYPE properties SYSTEM \"http://java.sun.com/dtd/properties.dtd\">";

    private static final class Input extends InputStream {
        private final byte[] bytes;
        private final int failClose;
        private int position;
        private int closed;

        Input(byte[] bytes, int failClose) {
            this.bytes = bytes;
            this.failClose = failClose;
        }

        @Override
        public int read() {
            return position == bytes.length ? -1 : bytes[position++] & 255;
        }

        @Override
        public int read(byte[] target, int offset, int length) {
            if (length == 0) return 0;
            int count = Math.min(3, Math.min(length, bytes.length - position));
            if (count == 0) return -1;
            System.arraycopy(bytes, position, target, offset, count);
            position += count;
            return count;
        }

        @Override
        public void close() throws IOException {
            if (++closed == failClose) throw new IOException("close" + closed);
        }
    }

    private static final class Output extends ByteArrayOutputStream {
        private int closed;
        private int flushed;

        @Override
        public void close() {
            closed++;
        }

        @Override
        public void flush() {
            flushed++;
        }
    }

    private static void load(String xml, int closeFailure) {
        Input input = new Input(xml.getBytes(StandardCharsets.UTF_8), closeFailure);
        Properties properties = new Properties();
        try {
            properties.loadFromXML(input);
            System.out.println("loaded");
        } catch (InvalidPropertiesFormatException error) {
            System.out.println("invalid:" + (error.getCause() != null));
        } catch (IOException error) {
            System.out.println("io:" + error.getMessage());
        }
        System.out.println(input.closed + ":" + properties.getProperty("value"));
    }

    public static void main(String[] args) throws Exception {
        String valid = DTD + "<properties><comment>input</comment><entry key='value'>first</entry>"
                + "<entry key='value'>&amp;é&#x1f604;<![CDATA[<>]]></entry></properties>";
        load(valid, 0);
        load(DTD + "<properties><entry key='value'><![CDATA[&#x1f604;]]></entry></properties>", 0);
        load("<properties/>", 0);
        load(DTD + "<properties><entry key='value'>before error</entry><wrong/></properties>", 0);
        load(DTD + "<properties><entry>missing key</entry></properties>", 0);
        load(DTD + "<properties version='1.1'/>", 0);
        String entry = "<entry key='value'>first</entry>";
        load(DTD + "<properties><comment>first</comment>" + entry + "<comment>second</comment></properties>", 0);
        load(DTD + "<properties>" + entry + "<comment>after entry</comment></properties>", 0);
        load(DTD + "<properties>" + entry + "<![CDATA[outside entry]]></properties>", 0);
        load(DTD + "<properties undeclared='true'>" + entry + "</properties>", 0);
        load(valid, 1);
        load(valid, 2);

        Properties defaults = new Properties();
        defaults.setProperty("default", "excluded");
        Properties properties = new Properties(defaults);
        properties.setProperty("a<&\"'", "<>&\"'é😄");
        Output ascii = new Output();
        properties.storeToXML(ascii, "text<&é", "US-ASCII");
        System.out.print(ascii.toString("US-ASCII"));
        System.out.println(ascii.closed + ":" + (ascii.flushed > 0));

        for (String encoding : new String[] {"UTF-8", "UTF-16", "ISO-8859-1"}) {
            if ("ISO-8859-1".equals(encoding)) properties.setProperty("a<&\"'", "<>&\"'é");
            Output stream = new Output();
            properties.storeToXML(stream, null, encoding);
            Input input = new Input(stream.toByteArray(), 0);
            Properties roundTrip = new Properties();
            roundTrip.loadFromXML(input);
            System.out.println(encoding + ":" + roundTrip.equals(properties) + ":" + input.closed);
        }
        try {
            properties.storeToXML(new Output(), null, "NoSuchEncoding");
        } catch (UnsupportedEncodingException expected) {
            System.out.println(expected.getMessage());
        }
        properties.put(Integer.valueOf(1), "mixed");
        try {
            Output stream = new Output();
            properties.storeToXML(stream, null);
            System.out.println("string entries:" + !stream.toString("UTF-8").contains("mixed"));
        } catch (ClassCastException expected) {
            System.out.println(expected.getMessage());
        }
    }
}
