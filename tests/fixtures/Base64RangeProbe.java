import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.util.Arrays;
import java.util.Base64;

public class Base64RangeProbe {
    private static void roundTrip(Base64.Encoder encoder, Base64.Decoder decoder, int n) {
        byte[] source = new byte[n];
        for (int i = 0; i < n; ++i) source[i] = (byte)(i * 31 + i / 256);
        byte[] encoded = encoder.encode(source);
        byte[] into = new byte[encoded.length + 17];
        Arrays.fill(into, (byte) 93);
        int len = encoder.encode(source, into);
        if (len != encoded.length || !Arrays.equals(encoded, Arrays.copyOf(into, len))) {
            throw new AssertionError();
        }
        System.out.println(len + "/" + Arrays.hashCode(into));
        if (!Arrays.equals(source, decoder.decode(encoded))) throw new AssertionError();
        byte[] dest = new byte[n + 11];
        Arrays.fill(dest, (byte) 93);
        int used = decoder.decode(encoded, dest);
        if (used != n || !Arrays.equals(source, Arrays.copyOf(dest, n))) throw new AssertionError();
        int count = decoder.decode(encoded, encoded);
        if (count != n || !Arrays.equals(source, Arrays.copyOf(encoded, n))) throw new AssertionError();
        System.out.println(Arrays.hashCode(dest) + "/" + Arrays.hashCode(encoded));
    }

    private static void decode(Base64.Decoder decoder, int prefix, String tail, int capacity) {
        byte[] data = new byte[prefix + tail.length()];
        Arrays.fill(data, (byte)'a');
        for (int i = 0; i < tail.length(); ++i) data[i + prefix] = (byte)tail.charAt(i);
        byte[] dest = capacity < 0 ? data : new byte[capacity];
        if (dest != data) Arrays.fill(dest, (byte) 93);
        try {
            System.out.println(decoder.decode(data, dest));
        } catch (IllegalArgumentException ex) {
            System.out.println(ex.getMessage());
        }
        System.out.println(Arrays.hashCode(dest));
    }

    private static void streamRanges(Base64.Encoder encoder) throws IOException {
        byte[] data = new byte[32773];
        for (int i = 0; i < data.length; i++) data[i] = (byte) (i * 73 + i / 17);
        ByteArrayOutputStream sink = new ByteArrayOutputStream();
        try (OutputStream wrapped = encoder.wrap(sink)) {
            wrapped.write(data, 2, 5);
            wrapped.write(data, 7, data.length - 9);
        }
        byte[] expected = encoder.encode(Arrays.copyOfRange(data, 2, data.length - 2));
        byte[] actual = sink.toByteArray();
        if (!Arrays.equals(expected, actual)) throw new AssertionError();
        System.out.println("stream " + actual.length + "/" + Arrays.hashCode(actual));
    }

    public static void main(String[] args) throws IOException {
        streamRanges(Base64.getEncoder());
        streamRanges(Base64.getUrlEncoder().withoutPadding());
        streamRanges(Base64.getMimeEncoder());
        Base64.Decoder basic = Base64.getDecoder(), mime = Base64.getMimeDecoder();
        for (int n : new int[] {0, 1, 2, 3071, 3072, 3073, 6145, 65536}) {
            roundTrip(Base64.getEncoder(), basic, n);
            roundTrip(Base64.getUrlEncoder().withoutPadding(), Base64.getUrlDecoder(), n);
            roundTrip(Base64.getMimeEncoder(), mime, n);
        }
        for (int width : new int[] {4, 60, 4092, 4096, 4100, 8200}) {
            roundTrip(Base64.getMimeEncoder(width, new byte[]{'!', '\n'}).withoutPadding(), mime, 12347);
        }
        roundTrip(Base64.getMimeEncoder(4, new byte[7000]), mime, 10);
        for (int length : new int[]{128, 129, 4096, 4097}) {
            byte[] separator = new byte[length];
            Arrays.fill(separator, (byte)'!');
            roundTrip(Base64.getMimeEncoder(76, separator), mime, 172);
            separator[length - 1] = '=';
            try {
                Base64.getMimeEncoder(76, separator);
                throw new AssertionError();
            } catch (IllegalArgumentException ex) {
                System.out.println(ex.getMessage());
            }
        }
        for (String tail : new String[]{"!!YQ==", "!!!YQ=!=", "!!YQ==!!A", "!Y!W!J!j!!ZGVm!!Zg=="}) {
            decode(mime, 4092, tail, -1);
            decode(mime, 4092, tail, 4096);
        }
        for (int offset : new int[] {4095, 4096, 4097, 8191, 8192}) {
            decode(basic, offset, "?AA=", 10000);
            decode(basic, offset, "?AA=", -1);
            decode(basic, offset, "?AA=", 1);
            decode(mime, offset, "!\nAA", 10000);
        }
        for (String tail : new String[]{"!YQ==", "!YQ=", "!YQ=A", "!YQ==!", "!YQ==!A", "!YQ==\n=", "YWI=!"}) {
            decode(mime, 4092, tail, 4096);
            decode(mime, 4092, tail, -1);
        }
        byte[] data = new byte[3073];
        try {
            Base64.getEncoder().encode(data, data);
            throw new AssertionError();
        } catch (IllegalArgumentException ex) {
            System.out.println(ex.getMessage() + "/" + Arrays.hashCode(data));
        }
    }
}
