//! Comparar textos sin mayúsculas ni acentos. La usan varias piezas (con `#[path]`, para no depender de nada).
use alloc::string::String;
/// En minúsculas y sin acentos, para buscar y ordenar.
pub fn llano(s: &str) -> String {
    s.chars().flat_map(char::to_lowercase).map(|c| match c { 'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' => 'a', 'é' | 'è' | 'ë' | 'ê' => 'e', 'í' | 'ì' | 'ï' | 'î' => 'i', 'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o', 'ú' | 'ù' | 'ü' | 'û' => 'u', 'ç' => 'c', _ => c }).collect()
}
