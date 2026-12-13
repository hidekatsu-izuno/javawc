import java.io.*;
import java.util.Arrays;
import java.util.zip.*;

public final class ZipFilterProbe {
    static class Source extends DeflaterInputStream {
        Source(InputStream in, Deflater codec) { super(in, codec, 37); }
        boolean matches(Deflater codec) { return def == codec && buf.length == 37; }
    }
    static class Sink extends InflaterOutputStream {
        Sink(OutputStream out, Inflater codec) { super(out, codec, 31); }
        boolean matches(Inflater codec) { return inf == codec && buf.length == 31; }
    }
    static class Target extends ByteArrayOutputStream {
        int closes;
        public void close() { closes++; }
    }
    static class BrokenSource extends ByteArrayInputStream {
        int closes;
        BrokenSource() { super(new byte[0]); }
        public void close() throws IOException { closes++; throw new IOException("source close"); }
    }
    static class BrokenFinish extends InflaterOutputStream {
        BrokenFinish(OutputStream target, Inflater codec) { super(target, codec); }
        public void finish() throws IOException { throw new IOException("finish"); }
    }
    static byte[] data() {
        byte[] bytes = new byte[70003];
        for (int i=0; i<bytes.length; i++) bytes[i] = (byte)(i * 17 + (i >>> 9));
        return bytes;
    }
    static byte[] compress(byte[] data, boolean supplied) throws Exception {
        ByteArrayInputStream source = new ByteArrayInputStream(data);
        Deflater codec = new Deflater();
        DeflaterInputStream in = supplied ? new Source(source, codec) : new DeflaterInputStream(source);
        if (supplied && !((Source)in).matches(codec)) throw new AssertionError();
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        byte[] scratch = new byte[63];
        if (in.read(scratch,1,0)!=0 || in.available()!=1 || in.markSupported()) throw new AssertionError();
        bytes.write(in.read());
        int n;
        while ((n=in.read(scratch,3,53))!=-1) bytes.write(scratch,3,n);
        if (in.read()!=-1 || in.available()!=0) throw new AssertionError();
        in.close();
        in.close();
        if (supplied && (!codec.finished() || codec.getBytesRead()!=data.length)) throw new AssertionError();
        codec.reset();
        codec.end();
        return bytes.toByteArray();
    }
    static void expand(byte[] compressed, byte[] expected, boolean supplied) throws Exception {
        Target bytes = new Target();
        Inflater codec = new Inflater();
        InflaterOutputStream out = supplied ? new Sink(bytes, codec) : new InflaterOutputStream(bytes);
        if (supplied && !((Sink)out).matches(codec)) throw new AssertionError();
        out.write(compressed,0,0);
        out.write(compressed[0]);
        out.flush();
        for (int i=1; i<compressed.length; i+=23)
            out.write(compressed,i,Math.min(23,compressed.length-i));
        out.finish();
        out.close();
        out.close();
        if (bytes.closes!=1 || !Arrays.equals(bytes.toByteArray(),expected)) throw new AssertionError();
        if (supplied && (!codec.finished() || codec.getBytesWritten()!=expected.length)) throw new AssertionError();
        codec.reset();
        codec.end();
        try { out.write(42); throw new AssertionError(); }
        catch (IOException e) { System.out.println(e.getMessage()); }
    }
    static void failures() throws Exception {
        try { new DeflaterInputStream(null); }
        catch (NullPointerException e) { System.out.println(e.getMessage()); }
        try { new InflaterOutputStream(new Target(), null); }
        catch (NullPointerException e) { System.out.println(e.getMessage()); }
        DeflaterInputStream in = new DeflaterInputStream(new ByteArrayInputStream(data()));
        try { in.skip(-1); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        in.mark(1);
        try { in.reset(); }
        catch (IOException e) { System.out.println(e.getMessage()); }
        System.out.println(in.skip(7) + " " + (in.skip(Long.MAX_VALUE)>0) + " " + in.available());
        in.close();
        try { in.read(); }
        catch (IOException e) { System.out.println(e.getMessage()); }
        BrokenSource broken = new BrokenSource();
        Deflater def = new Deflater();
        DeflaterInputStream input = new DeflaterInputStream(broken,def);
        try { input.close(); }
        catch (IOException e) { System.out.println(e.getMessage()); }
        input.close();
        System.out.println("source closes " + broken.closes);
        def.end();
        Target sink = new Target();
        Inflater inf = new Inflater();
        BrokenFinish output = new BrokenFinish(sink,inf);
        try { output.close(); }
        catch (IOException e) { System.out.println(e.getMessage()); }
        output.close();
        System.out.println("sink closes " + sink.closes);
        inf.end();
        Target target = new Target();
        try (InflaterOutputStream out = new InflaterOutputStream(target)) {
            out.write(new byte[]{0,0,0,0});
            throw new AssertionError();
        } catch (ZipException e) { System.out.println("invalid " + target.closes); }
        Inflater dictionary = new Inflater();
        InflaterOutputStream stream = new InflaterOutputStream(new Target(), dictionary);
        try {
            // A zlib stream header with FDICT followed by the dictionary identifier.
            stream.write(new byte[]{0x78, (byte)0xbb, 0, 0, 0, 1});
            throw new AssertionError();
        } catch (ZipException e) { System.out.println(e.getMessage()); }
        stream.close();
        dictionary.end();
    }
    public static void main(String[] args) throws Exception {
        byte[] data = data();
        if (args.length==2) {
            try (FileOutputStream out = new FileOutputStream(args[0])) { out.write(compress(data,true)); }
            return;
        }
        if (args.length==1) {
            expand(java.nio.file.Files.readAllBytes(java.nio.file.Paths.get(args[0])),data,true);
            return;
        }
        expand(compress(data,false),data,true);
        expand(compress(data,true),data,false);
        expand(compress(new byte[0],true),new byte[0],false);
        failures();
    }
}
