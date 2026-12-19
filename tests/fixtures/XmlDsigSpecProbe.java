import java.util.*;
import java.security.spec.PSSParameterSpec;
import javax.xml.crypto.XMLStructure;
import javax.xml.crypto.dsig.*;
import javax.xml.crypto.dsig.spec.*;

public class XmlDsigSpecProbe {
    static class Style implements XMLStructure {
        public boolean isFeatureSupported(String feature) { return false; }
    }

    @SuppressWarnings({"unchecked", "rawtypes"})
    public static void main(String[] args) throws Exception {
        List<String> prefixes = new ArrayList<>(List.of(ExcC14NParameterSpec.DEFAULT, "ns"));
        ExcC14NParameterSpec exc = new ExcC14NParameterSpec(prefixes);
        prefixes.clear();
        System.out.println(exc.getPrefixList());
        System.out.println(new ExcC14NParameterSpec().getPrefixList().size());
        try { exc.getPrefixList().clear(); }
        catch (UnsupportedOperationException ex) { System.out.println("immutable"); }
        try { new ExcC14NParameterSpec((List)List.of(12)); }
        catch (ClassCastException ex) { System.out.println("prefix type"); }
        Map<String, String> ns = new HashMap<>();
        ns.put("x", "urn:x");
        XPathFilterParameterSpec xpath = new XPathFilterParameterSpec("//x:a", ns);
        XPathType step = new XPathType("//x:b", XPathType.Filter.INTERSECT, ns);
        ns.clear();
        System.out.println(xpath.getXPath() + " " + xpath.getNamespaceMap().get("x"));
        System.out.println(step.getExpression() + " " + step.getNamespaceMap().get("x"));
        System.out.println(step.getFilter() == XPathType.Filter.INTERSECT);
        System.out.println(new XPathFilterParameterSpec("true()").getNamespaceMap().size());
        try { step.getNamespaceMap().remove("x"); }
        catch (UnsupportedOperationException ex) { System.out.println("immutable"); }
        try { new XPathFilterParameterSpec(".", (Map) Map.of(23, "bad")); }
        catch (ClassCastException ex) { System.out.println("key type"); }
        XPathFilter2ParameterSpec filter = new XPathFilter2ParameterSpec(List.of(
            step, new XPathType("//a", XPathType.Filter.SUBTRACT), new XPathType("//b", XPathType.Filter.UNION)));
        for (XPathType x : filter.getXPathList()) System.out.println(x.getFilter());
        try { new XPathFilter2ParameterSpec(List.of()); }
        catch (IllegalArgumentException ex) { System.out.println(ex.getMessage()); }
        try { new XPathType("test", null); }
        catch (NullPointerException ex) { System.out.println(ex.getMessage()); }
        Style style = new Style();
        XSLTTransformParameterSpec xslt = new XSLTTransformParameterSpec(style);
        System.out.println(xslt.getStylesheet() == style);
        HMACParameterSpec hmac = new HMACParameterSpec(256);
        System.out.println(hmac.getOutputLength());
        PSSParameterSpec pss = new PSSParameterSpec(32);
        RSAPSSParameterSpec rsa = new RSAPSSParameterSpec(pss);
        System.out.println(rsa.getPSSParameterSpec() == pss);
        XMLSignatureFactory f = XMLSignatureFactory.getInstance("DOM");
        System.out.println(f.newCanonicalizationMethod(CanonicalizationMethod.EXCLUSIVE, exc).getParameterSpec() == exc);
        System.out.println(f.newTransform(Transform.XPATH, xpath).getParameterSpec() == xpath);
        System.out.println(f.newTransform(Transform.XPATH2, filter).getParameterSpec() == filter);
        System.out.println(f.newTransform(Transform.XSLT, xslt).getParameterSpec() == xslt);
        System.out.println(f.newSignatureMethod(SignatureMethod.HMAC_SHA256, hmac).getParameterSpec() == hmac);
        System.out.println(f.newSignatureMethod(SignatureMethod.RSA_PSS, rsa).getParameterSpec() == rsa);
        try { f.newSignatureMethod(SignatureMethod.RSA_SHA256, hmac); }
        catch (java.security.InvalidAlgorithmParameterException ex) { System.out.println("incompatible"); }
    }
}
