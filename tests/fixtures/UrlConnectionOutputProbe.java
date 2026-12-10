import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.ProtocolException;
import java.net.URL;
import java.net.URLConnection;
import java.net.UnknownServiceException;

public class UrlConnectionOutputProbe {
    public static void main(String[] args) throws Exception {
        String address = args[0];
        HttpURLConnection disabled = http(address + "/unused");
        try {
            disabled.getOutputStream();
        } catch (ProtocolException expected) {
            System.out.println("disabled=" + expected.getMessage());
        }

        HttpURLConnection buffered = http(address + "/buffered");
        System.out.println("default=" + buffered.getDoOutput());
        buffered.setDoOutput(true);
        OutputStream output = buffered.getOutputStream();
        System.out.println("opened=" + (output == buffered.getOutputStream()) + "/"
                + buffered.getDoOutput() + "/" + buffered.getRequestMethod());
        try {
            buffered.setDoOutput(false);
        } catch (IllegalStateException expected) {
            System.out.println("connected=" + expected.getMessage());
        }
        output.write(0x161);
        output.write(new byte[] {0, 'b', 'c', 0}, 1, 2);
        output.flush();
        HttpURLConnection count = http(address + "/seen");
        System.out.println("beforeResponse=" + read(count));
        count.disconnect();
        output.close();
        output.write('d');
        output.write(null, 0, -2);
        System.out.println("body=" + read(buffered));
        try {
            buffered.getOutputStream();
        } catch (ProtocolException expected) {
            System.out.println("afterResponse=" + expected.getMessage());
        }
        buffered.disconnect();
        output.close();

        HttpURLConnection unopened = http(address + "/unused");
        unopened.setDoOutput(true);
        System.out.println("unopened=" + read(unopened));
        unopened.disconnect();

        HttpURLConnection put = http(address + "/put");
        put.setRequestMethod("PUT");
        put.setDoOutput(true);
        put.getOutputStream().write(new byte[] {'x', 'y'});
        System.out.println("put=" + read(put));
        put.disconnect();

        for (int status : new int[] {302, 307, 308}) {
            HttpURLConnection redirect = http(address + "/redirect-" + status);
            redirect.setDoOutput(true);
            redirect.setRequestProperty("Content-Type", "application/example");
            redirect.setRequestProperty("X-Probe", "kept");
            try (OutputStream body = redirect.getOutputStream()) {
                body.write('v');
            }
            System.out.println("redirect=" + status + "/" + read(redirect));
            redirect.disconnect();
        }

        HttpURLConnection trace = http(address);
        trace.setRequestMethod("TRACE");
        trace.setDoOutput(true);
        try {
            trace.getOutputStream();
        } catch (ProtocolException expected) {
            System.out.println("trace=" + expected.getMessage());
        }

        URLConnection file = new URL("file:/output-probe").openConnection();
        file.setDoOutput(true);
        try {
            file.getOutputStream();
        } catch (UnknownServiceException expected) {
            System.out.println("file=" + file.getDoOutput() + "/" + expected.getMessage());
        }
    }

    private static HttpURLConnection http(String address) throws Exception {
        return (HttpURLConnection) new URL(address).openConnection();
    }

    private static String read(HttpURLConnection connection) throws Exception {
        try (InputStream input = connection.getInputStream()) {
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            byte[] buffer = new byte[14];
            int length;
            while ((length = input.read(buffer)) != -1) {
                bytes.write(buffer, 0, length);
            }
            return bytes.toString("ISO-8859-1");
        }
    }
}
