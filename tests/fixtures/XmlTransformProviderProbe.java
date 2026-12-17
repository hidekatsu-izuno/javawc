import java.io.OutputStream;
import java.security.*;
import java.security.spec.AlgorithmParameterSpec;
import java.util.Collections;
import javax.xml.crypto.*;
import javax.xml.crypto.dsig.*;
import javax.xml.crypto.dsig.spec.TransformParameterSpec;

public class XmlTransformProviderProbe extends TransformService {
    static final class Custom extends Provider {
        Custom() {
            super("CustomXML", 1.0, "Custom XML");
            putService(new Service(this,"TransformService","urn:test:xml",XmlTransformProviderProbe.class.getName(),null,Collections.singletonMap("MechanismType","TEST")));
            putService(new Service(this,"TransformService","urn:test:default",XmlTransformProviderProbe.class.getName(),null,null));
        }
    }
    public void init(TransformParameterSpec p) {}
    public void init(XMLStructure p, XMLCryptoContext c) {}
    public void marshalParams(XMLStructure p, XMLCryptoContext c) {}
    public AlgorithmParameterSpec getParameterSpec() { return null; }
    public boolean isFeatureSupported(String feature) { return false; }
    public Data transform(Data data, XMLCryptoContext context) { return data; }
    public Data transform(Data data, XMLCryptoContext context, OutputStream out) { return data; }
    static void check(TransformService t) throws Exception {
        System.out.println(t.getProvider().getName()+":"+t.getAlgorithm()+":"+t.getMechanismType());
        t.init(null);
        Data data = new Data() {};
        System.out.println(((Transform)t).transform(data,null)==data);
    }
    public static void main(String[] args) throws Exception {
        Provider p = new Custom();
        check(TransformService.getInstance("urn:test:default","DOM",p));
        try { TransformService.getInstance("urn:test:xml","DOM",p); }
        catch (NoSuchAlgorithmException e) { System.out.println("mismatch"); }
        Provider[] before = Security.getProviders();
        System.out.println(Security.insertProviderAt(p, 1));
        System.out.println(Security.addProvider(new Custom()));
        Provider[] installed = Security.getProviders();
        installed[0] = null;
        System.out.println(Security.getProviders()[0] == p);
        System.out.println(Security.getAlgorithms("TransformService").contains("URN:TEST:XML"));
        Security.removeProvider("CustomXML");
        System.out.println(Security.getProviders()[0] == before[0]);
        System.out.println(Security.addProvider(p) == before.length + 1);
        check(TransformService.getInstance("urn:test:xml","TEST","CustomXML"));
        check(TransformService.getInstance("urn:test:xml","TEST"));
        Security.removeProvider("CustomXML");
        try { TransformService.getInstance("urn:test:xml","TEST","CustomXML"); }
        catch (NoSuchProviderException e) { System.out.println("removed"); }
    }
}
