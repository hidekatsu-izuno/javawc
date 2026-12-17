import java.net.URL;
import java.security.cert.Certificate;
import javax.net.ssl.*;

public class HttpsConnectionProbe extends HttpsURLConnection {
    HttpsConnectionProbe() throws Exception { super(new URL("https://example.invalid/")); }
    public void connect() {}
    public void disconnect() {}
    public boolean usingProxy() { return false; }
    public String getCipherSuite() { return "TEST"; }
    public Certificate[] getLocalCertificates() { return null; }
    public Certificate[] getServerCertificates() throws SSLPeerUnverifiedException {
        throw new SSLPeerUnverifiedException("no peer");
    }
    public static void main(String[] args) throws Exception {
        HostnameVerifier original = getDefaultHostnameVerifier();
        SSLSocketFactory initial = getDefaultSSLSocketFactory();
        HttpsConnectionProbe a = new HttpsConnectionProbe();
        HostnameVerifier custom = (host, session) -> host.equals("example.invalid");
        setDefaultHostnameVerifier(custom);
        HttpsConnectionProbe b = new HttpsConnectionProbe();
        System.out.println(a.hostnameVerifier == original);
        System.out.println(b.getHostnameVerifier() == custom);
        System.out.println(a.getSSLSocketFactory() == initial);
        a.setHostnameVerifier(custom);
        System.out.println(a.getHostnameVerifier().verify(a.getURL().getHost(), null));
        b.setHostnameVerifier(original);
        b.setSSLSocketFactory(initial);
        System.out.println(b.getLocalPrincipal() == null);
        System.out.println(b.getSSLSession().isPresent());
        try { b.getPeerPrincipal(); } catch (SSLPeerUnverifiedException e) { System.out.println(e.getMessage()); }
        try { b.setHostnameVerifier(null); } catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { setDefaultSSLSocketFactory(null); } catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        setDefaultHostnameVerifier(original);
        setDefaultSSLSocketFactory(initial);
    }
}
