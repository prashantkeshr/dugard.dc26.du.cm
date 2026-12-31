import { geoCentroid } from 'd3-geo'
import { feature } from 'topojson-client'
import { alpha2ToNumeric, getName, registerLocale } from 'i18n-iso-countries'
import en from 'i18n-iso-countries/langs/en.json'
import detailed from 'world-atlas/countries-50m.json'
import land110 from 'world-atlas/land-110m.json'

registerLocale(en)
const countries = feature(detailed as any, (detailed as any).objects.countries) as any
export const land = feature(land110 as any, (land110 as any).objects.land) as any

export const countryName = (code: string) => getName(code, 'en') ?? code

export function countryPoint(code: string): [lon: number, lat: number] | null {
  const id = alpha2ToNumeric(code)
  const found = id && countries.features.find((f: any) => f.id === id)
  return found ? geoCentroid(found) : null
}
