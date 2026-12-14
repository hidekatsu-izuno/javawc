import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.util.Properties;
import javax.xml.transform.TransformerException;

public final class PropertiesXmlStreamProbe {
    private static final String XML = "<!DOCTYPE properties SYSTEM 'http://java.sun.com/dtd/properties.dtd'>"
            + "<properties><entry key='first'>one</entry><entry key='second'>two</entry></properties>";

    public static void main(String[] args) throws Exception {
        load(false);
        load(true);
        Properties properties = new Properties();
        properties.setProperty("a", "x");
        write(properties, null, 0);
        write(properties, "UTF8", 0);
        write(properties, "US-ASCII", 0);
        for (int failure = 1; failure <= 4; failure++) write(properties, null, failure);

        Properties empty = new Properties();
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        empty.storeToXML(bytes, null);
        System.out.print(bytes.toString("UTF-8"));
        bytes.reset();
        empty.setProperty("", "");
        empty.storeToXML(bytes, "");
        System.out.print(bytes.toString("UTF-8"));
    }

    private static void load(boolean fail) throws IOException {
        StringBuilder trace = new StringBuilder();
        Properties properties = new Properties() {
            @Override public synchronized Object setProperty(String key, String value) {
                trace.append("set(").append(key).append(") ");
                if (fail && key.equals("second")) throw new IllegalStateException("property callback");
                return super.setProperty(key, value);
            }
        };
        ByteArrayInputStream input = new ByteArrayInputStream(XML.getBytes(StandardCharsets.UTF_8)) {
            @Override public void close() {
                trace.append("close(").append(properties.getProperty("first")).append(") ");
            }
        };
        try {
            properties.loadFromXML(input);
            System.out.println("load ok");
        } catch (IllegalStateException expected) {
            System.out.println(expected.getMessage());
        }
        System.out.println(trace.toString() + properties.getProperty("first") + " " + properties.getProperty("second"));
    }

    private static void write(Properties properties, String encoding, int failure) throws Exception {
        TraceOutput output = new TraceOutput(failure);
        try {
            if (encoding == null) properties.storeToXML(output, null);
            else properties.storeToXML(output, null, encoding);
            System.out.println("write ok");
        } catch (Exception error) {
            for (Throwable cause = error; cause != null; cause = cause.getCause()) {
                System.out.println(cause.getClass().getName() + " " + (cause == output.original));
                if (cause instanceof TransformerException) {
                    TransformerException wrapped = (TransformerException) cause;
                    System.out.println("no locator: " + (wrapped.getLocator() == null));
                }
            }
        }
        System.out.println(output.trace.toString() + " bytes=" + output.bytes + " singles=" + output.singles);
    }

    private static final class TraceOutput extends OutputStream {
        private final StringBuilder trace = new StringBuilder();
        private final IOException original = new IOException("stream exception");
        private final int failure;
        private int bytes;
        private int singles;
        private int flushes;

        TraceOutput(int failure) { this.failure = failure; }

        @Override public void write(int value) {
            singles++;
            bytes++;
        }

        @Override public void write(byte[] array) throws IOException {
            trace.append("whole ");
            super.write(array);
        }

        @Override public void write(byte[] array, int offset, int length) throws IOException {
            trace.append("slice(").append(array.length).append(",").append(offset).append(",")
                    .append(length).append(") ");
            if (failure == 1) throw original;
            if (failure == 2) throw new IllegalStateException("unchecked exception");
            bytes += length;
        }

        @Override public void flush() throws IOException {
            trace.append("flush ");
            if (++flushes == failure - 2) throw original;
        }

        @Override public void close() { trace.append("close "); }
    }
}
